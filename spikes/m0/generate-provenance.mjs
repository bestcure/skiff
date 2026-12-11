#!/usr/bin/env node
import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const M0_DIR = path.dirname(fileURLToPath(import.meta.url));
const MANIFEST_PATH = path.join(M0_DIR, "provenance-manifest.json");
const EXCLUDE_DIRS = new Set(["target", "node_modules", "dist", "tmp", ".vite"]);

function sha256FileNormalized(absPath) {
  const ext = path.extname(absPath).toLowerCase();
  const binaryExts = new Set([".png", ".ico", ".icns", ".exe", ".dll", ".pdb"]);
  const buf = fs.readFileSync(absPath);
  const data = binaryExts.has(ext)
    ? buf
    : Buffer.from(buf.toString("utf8").replace(/\r\n/g, "\n"), "utf8");
  return crypto.createHash("sha256").update(data).digest("hex");
}

function walkFiles(dir, prefix = "") {
  const out = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
    if (EXCLUDE_DIRS.has(entry.name)) continue;
    const rel = prefix ? `${prefix}/${entry.name}` : entry.name;
    const abs = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      out.push(...walkFiles(abs, rel));
    } else if (entry.isFile()) {
      out.push({ rel, abs });
    }
  }
  return out;
}

function classifyEvidenceProvenance(relPath) {
  if (
    relPath === "SP-05/raw/test-output.log" ||
    relPath === "SP-05/raw/crash-recovery.log" ||
    relPath === "SP-05/raw/backup-manifest.json" ||
    relPath === "SP-05/raw/fts5-korean-benchmark.json" ||
    relPath === "SP-03/raw/capability-matrix.json" ||
    relPath === "SP-03/raw/classifier-tests.log"
  ) {
    return "fresh_trackA_remediation";
  }
  if (relPath === "SP-03/raw/claude/05-file.log" || relPath === "SP-03/raw/codex/05-file.log" || relPath === "SP-03/raw/agy/05-file.log") {
    return "round4_reprobe_allowlist_sanitized_trackA";
  }
  if (
    relPath === "SP-03/raw/claude/03-stream.log" ||
    relPath === "SP-03/raw/claude/09-live-input.log" ||
    relPath.startsWith("SP-03/raw/codex/") ||
    relPath === "SP-03/raw/agy/03-stream.log" ||
    relPath === "SP-03/raw/agy/09-live-input.log" ||
    relPath === "SP-03/raw/agy/10-cancel.log"
  ) {
    return "preserved_round0_to_round1_allowlist_sanitized_trackA";
  }
  if (relPath === "SP-01/raw/unit-tests.log") {
    return "preserved_round4_run";
  }
  if (relPath.startsWith("SP-01/raw/")) {
    return "preserved_round3_373e37d";
  }
  if (relPath.startsWith("SP-02/raw/") || relPath.startsWith("SP-03/raw/")) {
    return "preserved_round0_to_round1_ab_7b28fdd";
  }
  if (relPath.startsWith("wave0-env/raw/")) {
    return "preserved_wave0_baseline";
  }
  return "source_or_report";
}

function buildManifest() {
  const spikeDirs = ["wave0-env", "SP-01", "SP-02", "SP-03", "SP-05"];
  const sources = {};
  const rawEvidence = {};
  const treeHasher = crypto.createHash("sha256");

  for (const sp of spikeDirs) {
    const absSp = path.join(M0_DIR, sp);
    if (!fs.existsSync(absSp)) continue;
    for (const f of walkFiles(absSp, sp)) {
      const hash = sha256FileNormalized(f.abs);
      treeHasher.update(`${f.rel}:${hash}\n`);
      if (f.rel.includes("/raw/")) {
        rawEvidence[f.rel] = {
          sha256: hash,
          provenance: classifyEvidenceProvenance(f.rel),
        };
      } else {
        sources[f.rel] = { sha256: hash };
      }
    }
  }

  return {
    schema_version: 1,
    scope: "M0 Wave 0 & Wave 1 Track A Remediation (SP-01, SP-02, SP-03, SP-05)",
    base_commit_sha: "4a2e999231486baea66951f8f100bb0b2e5e7572",
    commit_separation_policy:
      "Candidate Code Commit (Track A fixes + provenance-manifest.json) is committed BEFORE sequential Codex & Claude targeted verification; Report Archive Commit subsequently records unmodified .orchestration/reports/trackA-<short>/ + STATUS.md.",
    historical_evidence_limitations: {
      summary:
        "Preserved Round 0/1 SP-03 raw logs below retain abbreviated or partial COMMAND headers as originally captured; they were allowlist-sanitized for CLD-021 without fabricating historical CLI arguments. run-probes.mjs (09-live-input) is fixed for any future re-run.",
      abbreviated_or_partial_command_headers: [
        "SP-03/raw/claude/03-stream.log",
        "SP-03/raw/claude/04-resume.log",
        "SP-03/raw/claude/06-image.log",
        "SP-03/raw/claude/07-mcp.log",
        "SP-03/raw/claude/08-approval.log",
        "SP-03/raw/claude/09-live-input.log",
        "SP-03/raw/claude/10-cancel.log",
        "SP-03/raw/claude/11-sandbox.log",
        "SP-03/raw/codex/04-resume.log",
        "SP-03/raw/codex/06-image.log",
        "SP-03/raw/codex/07-mcp.log",
        "SP-03/raw/codex/08-approval.log",
        "SP-03/raw/codex/10-cancel.log",
        "SP-03/raw/codex/11-sandbox.log",
        "SP-03/raw/agy/04-resume.log",
        "SP-03/raw/agy/06-image.log",
        "SP-03/raw/agy/08-approval.log",
        "SP-03/raw/agy/10-cancel.log",
        "SP-03/raw/agy/11-sandbox.log",
      ],
    },
    environment: {
      os: "Windows 11 Pro 10.0.26300.0 x86_64",
      node: process.version,
      rustc: "1.100.1",
      cargo: "1.100.1",
      msvc: "14.44.35207",
      webview2: "158.0.4370.61",
      clis: {
        claude: "2.1.341 (Claude Code)",
        codex: "codex-cli 0.175.0",
        agy_wave0: "1.5.27",
        agy_round4: "1.5.28",
      },
    },
    source_tree_sha256: treeHasher.digest("hex"),
    source_file_count: Object.keys(sources).length,
    raw_evidence_count: Object.keys(rawEvidence).length,
    sources,
    raw_evidence: rawEvidence,
  };
}

const isVerify = process.argv.includes("--verify");
const computed = buildManifest();

if (isVerify) {
  const committed = JSON.parse(fs.readFileSync(MANIFEST_PATH, "utf8"));
  assert.equal(computed.source_tree_sha256, committed.source_tree_sha256, "source_tree_sha256 drifted");
  assert.deepEqual(computed.sources, committed.sources, "sources manifest drifted");
  assert.deepEqual(computed.raw_evidence, committed.raw_evidence, "raw_evidence manifest drifted");
  console.log(`PROVENANCE VERIFIED OK (${computed.source_file_count} sources, ${computed.raw_evidence_count} raw files, tree=${computed.source_tree_sha256})`);
} else {
  fs.writeFileSync(MANIFEST_PATH, JSON.stringify(computed, null, 2) + "\n", "utf8");
  console.log(`PROVENANCE GENERATED (${computed.source_file_count} sources, ${computed.raw_evidence_count} raw files, tree=${computed.source_tree_sha256})`);
}
