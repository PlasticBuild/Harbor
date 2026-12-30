// Run in the harbor-rsg directory. Dependencies are used only for development.
const { spawnSync } = require("node:child_process");
const path = require("node:path");
const root = path.resolve(__dirname, "..");
const app = process.env.READER_APP || path.join(root, "dist-build", "bundle");
function run(args, cwd) {
    const r = spawnSync(process.execPath, args, { cwd, encoding: "utf8", timeout: 90000 });
    if (r.error) throw r.error;
    const result = r.stdout + r.stderr;
    process.stdout.write(result);
    if (r.status !== 0 || /FAIL|error BS|Error occurred/.test(result)) throw Error("Test failure");
    return result;
}
run([require.resolve("brighterscript/dist/cli.js"), "--createPackage", "false", "--copyToStaging", "false"], app);
const components = ["Engine","Runtime","Web","BaseAppScene"].map(n => path.join(app,"components",n+".brs"));
for (const name of ["Quick","Pages","Checks"]) {
    const out = run([require.resolve("brs/bin/cli.js"), "-r", "tests", ...components, "tests/"+name+".brs"], root);
    if (!out.includes("COMPLETE")) throw Error(name+" did not finish");
}
