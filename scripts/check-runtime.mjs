// Says whether Windows programs need the Visual C++ runtime, which a clean
// PC doesn't have. Import names are plain text in an .exe.
//   node scripts/check-runtime.mjs a.exe b.exe
import { readFileSync } from "node:fs";

let bad = 0;
for (const file of process.argv.slice(2)) {
  const found = readFileSync(file).toString("latin1").match(/(VCRUNTIME|MSVCP)140[A-Z0-9_]*\.dll/gi);
  if (found) {
    bad++;
    console.log(`::error::${file} needs ${[...new Set(found)].join(", ")}: it won't start on a PC without the Visual C++ runtime`);
  } else console.log(`${file}: no Visual C++ runtime needed`);
}
process.exit(bad ? 1 : 0);
