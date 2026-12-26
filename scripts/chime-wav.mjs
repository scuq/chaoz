// Writes the chime of a reminder (F107) to app/Chaoz/Resources/Reminder.wav, from the same
// samples that the web client plays (web/app/src/lib/chime.js). Run it after a change of the notes:
//     node scripts/chime-wav.mjs
import { writeFileSync } from "node:fs";
import { wav } from "../web/app/src/lib/chime.js";

const out = new URL("../app/Chaoz/Resources/Reminder.wav", import.meta.url);
writeFileSync(out, wav());
console.log(`wrote ${out.pathname}`);
