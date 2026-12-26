// Node 运行入口（由 Hi 编译器生成）：node run.js
const fs = require("fs");
const path = require("path");
const HiWeb = require("./hi_runtime.js");

const wasmPath = path.join(__dirname, "app.wasm");
HiWeb.run(new Uint8Array(fs.readFileSync(wasmPath)), {
  onWrite: function (s) { process.stdout.write(s); }
}).catch(function (e) {
  console.error(e && e.stack ? e.stack : String(e));
  process.exit(1);
});
