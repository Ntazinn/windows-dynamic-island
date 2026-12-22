// Wrapper around the Tauri CLI (`bun tauri ...`). Builds capture their
// output and, on failure, re-emit the tail as GitHub Actions error
// annotations, so a failed CI build is diagnosable from the run page
// even without log access. Anything else (dev) inherits the terminal.
import { spawn } from "node:child_process";

const args = process.argv.slice(2);
const cli = "node_modules/@tauri-apps/cli/tauri.js";
const capture = args.includes("build");

const child = spawn("bun", [cli, ...args], {
	stdio: capture ? ["inherit", "pipe", "pipe"] : "inherit",
});

let output = "";
if (capture) {
	for (const stream of [child.stdout, child.stderr]) {
		stream?.on("data", (chunk: Buffer) => {
			const text = chunk.toString();
			output += text;
			process.stdout.write(text);
		});
	}
}

child.on("close", (code) => {
	if (capture && code !== 0) {
		const lines = output.split("\n");
		const interesting = lines.filter((line) =>
			/error(\[|:)|--> |could not compile|undefined|unresolved|mismatched|expected|cannot find/i.test(line),
		);
		const tail = (interesting.length ? interesting : lines).slice(-9);
		for (const line of tail) {
			const clean = line.replace(/%/g, "%25").replace(/\r/g, "%0D").trim();
			if (clean) console.log(`::error::${clean}`);
		}
	}
	process.exit(code ?? 1);
});
