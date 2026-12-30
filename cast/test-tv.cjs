// Node 24, 7-Zip and the tv_local example built in release mode.
const https=require("node:https"), fs=require("node:fs"), os=require("node:os");
const assert=require("node:assert/strict"), path=require("node:path"), {spawn,execFileSync}=require("node:child_process");
const crypto=require("node:crypto");
const root=fs.mkdtempSync(path.join(os.tmpdir(),"harbor-test-"));
const dir=path.join(root,"tv-fixture");fs.mkdirSync(dir);
if(process.argv[3])fs.copyFileSync(process.argv[3],path.join(dir,"ffmpeg-9.1.exe"));
const child=spawn(process.argv[2],[dir],{windowsHide:true});
let log="",ca;
child.stdout.on("data",b=>log+=b);child.stderr.on("data",b=>process.stderr.write(b));
const sleep=ms=>new Promise(resolve=>setTimeout(resolve,ms));
function req(url,body,status=200,trust=ca){
 return new Promise((resolve,reject)=>{
 const r=https.request({hostname:"127.0.0.1",port:8796,path:url,agent:false,ca:trust,timeout:20000,method:body===undefined?"GET":"POST",headers:body===undefined?{}:{"Content-Length":Buffer.byteLength(body)}},res=>{
 let parts=[];res.on("data",part=>parts.push(part));res.on("end",()=>{
 if(res.statusCode!==status)reject(Error("unexpected HTTP status "+res.statusCode));else resolve(Buffer.concat(parts))
 })});
 r.on("timeout",()=>r.destroy(Error("request timeout")));r.on("error",reject);r.end(body);
 })
}
(async()=>{
 for(let n=0;n<900&&!log.includes("Pairing code")&&child.exitCode===null;n++)await sleep(200);
 const pin=log.match(/Pairing code\s+(\d{8})/)?.[1];if(!pin)throw Error("No PIN");
 const zip=path.join(dir,"Roku","Harbor-TV-0.4.0.zip");
 ca=execFileSync("7z",["e","-so",zip,"harbor-ca.pem"]);
 assert.match(ca.toString(),/BEGIN CERTIFICATE/);
 await assert.rejects(req("/challenge",undefined,403,[]),e=>/CERT|ISSUER|VERIFY/.test(e.code));
 await req("/pair/no","cast",403);
 const [token,key]=(await req("/pair/"+pin,"cast")).toString().split(":");
 assert.equal(key.length,32);
 const base="/"+token+"/";
 let state="";
 for(let i=0;i<28;i++){state=(await req(base+"state")).toString();if(state==="live"||state==="error")break;await sleep(500)}
 assert.equal(state,"live");
 await req(base+"press","a",200).then(r=>assert.equal(r.toString(),"blocked"));
 await req(base+"press","ab",400);
 assert.equal((await req(base+"qr","cast")).toString(),"qr:local.test");
 const qr=await req(base+"qr.png");
 assert.equal(qr.readUInt32BE(16),512);
 assert.equal(qr.readUInt32BE(20),512);
 const before=await req(base+"preview.jpg");
 assert.equal((await req(base+"field","cast")).toString(),"site:local.test");
 for(const c of "Test 1!@.")assert.equal((await req(base+"press",c)).toString(),"OK");
 await sleep(550);
 const after=await req(base+"preview.jpg");
 assert.notDeepEqual(after,before);
 const list=(await req(base+"live.m3u8")).toString();
 const segment=await req(base+list.match(/part\d+\.ts/)[0]);
 assert.equal(segment[0],71);
 await req(base+"stop","cast");
 const challenge=await req("/challenge");
 const proof=crypto.createHmac("sha256",key).update(challenge).digest("hex");
 const again=(await req("/resume/"+proof,"cast")).toString();
 await req("/resume/"+proof,"cast",403);
 await req(base+"state",undefined,403);
 assert.match((await req("/"+again+"/state")).toString(),/starting|preview|live/);
 await req("/"+again+"/stop","cast");
 console.log("PASS TLS trust, pairing, typing, QR enlargement, preview, HLS, reconnect and replay rejection");
 console.log("Generated archive:",zip);
})().catch(e=>{console.error(e.message.slice(0,180));process.exitCode=1;child.kill()})
