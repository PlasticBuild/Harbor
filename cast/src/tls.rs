use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa,
    KeyPair, KeyUsagePurpose,
};
use std::{fs, io::Write, net::Ipv4Addr, path::Path};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
pub fn protect(bytes: &[u8], seal: bool) -> Result<Vec<u8>, String> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: bytes.len() as u32,
            pbData: bytes.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB::default();
        let ok = if seal {
            CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            return Err("Windows could not unlock the TV pairing for this user.".into());
        }
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData as _);
        Ok(result)
    }
}
fn bundle(root: &Path, ca: &str, ip: Ipv4Addr) -> Result<(), Box<dyn std::error::Error>> {
    let folder = root.join("Roku");
    fs::create_dir_all(&folder)?;
    let mut tmp = tempfile::NamedTempFile::new_in(&folder)?;
    let mut zip = zip::ZipWriter::new(&mut tmp);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in [
        ("manifest", include_str!("../roku/manifest")),
        ("source/main.brs", include_str!("../roku/source/main.brs")),
        (
            "components/CastLink.xml",
            include_str!("../roku/components/CastLink.xml"),
        ),
        (
            "components/CastScene.xml",
            include_str!("../roku/components/CastScene.xml"),
        ),
        (
            "components/CastScene.brs",
            include_str!("../roku/components/CastScene.brs"),
        ),
        (
            "components/Controls.brs",
            include_str!("../roku/components/Controls.brs"),
        ),
        (
            "components/Link.brs",
            include_str!("../roku/components/Link.brs"),
        ),
        (
            "components/Keyboard.brs",
            include_str!("../roku/components/Keyboard.brs"),
        ),
        ("harbor-ca.pem", ca),
    ] {
        zip.start_file(name, options)?;
        zip.write_all(data.as_bytes())?;
    }
    for (name, image) in [
        ("images/harbor-hd.png", include_bytes!("../roku/images/harbor-hd.png").as_slice()),
        ("images/harbor-fhd.png", include_bytes!("../roku/images/harbor-fhd.png").as_slice()),
    ] {
        zip.start_file(name, options)?;
        zip.write_all(image)?;
    }
    zip.start_file("host.txt", options)?;
    zip.write_all(ip.to_string().as_bytes())?;
    zip.finish()?;
    use sha2::Digest;
    let sha = format!("{:X}", sha2::Sha256::digest(fs::read(tmp.path())?));
    tmp.persist(folder.join(format!("Harbor-TV-{}.zip", crate::CHANNEL)))?;
    *crate::PACKAGE.lock().unwrap() = Some((ip, sha));
    Ok(())
}
pub fn config(
    root: &Path,
    ip: Ipv4Addr,
) -> Result<tiny_http::SslConfig, Box<dyn std::error::Error>> {
    let file = root.join("tv-authority.dpapi");
    let key = if file.exists() {
        let pem = protect(&fs::read(&file)?, false)?;
        KeyPair::from_pem(std::str::from_utf8(&pem)?)?
    } else {
        let key = KeyPair::generate()?;
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&file)?;
        f.write_all(&protect(key.serialize_pem().as_bytes(), true)?)?;
        key
    };
    let mut params = CertificateParams::default();
    params.distinguished_name = DistinguishedName::new();
    params
        .distinguished_name
        .push(DnType::CommonName, "Harbor TV private pairing");
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    let ca = params.self_signed(&key)?;
    bundle(root, &ca.pem(), ip)?;
    let mut leaf = CertificateParams::new(vec![ip.to_string()])?;
    leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let sk = KeyPair::generate()?;
    let cert = leaf.signed_by(&sk, &ca, &key)?;
    Ok(tiny_http::SslConfig {
        certificate: cert.pem().into_bytes(),
        private_key: sk.serialize_pem().into_bytes(),
    })
}
