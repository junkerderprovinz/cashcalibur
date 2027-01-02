import type { ComponentRow } from "@glimstone/solid";
import { t } from "./i18n.ts";

const TOOLS = [
  { name: "Argon2", hint: t("Stores your password so that nobody can read it."), repoUrl: "https://github.com/RustCrypto/password-hashes" },
  { name: "aws-lc-rs", hint: t("Handles the cryptography of the database and of HTTPS connections."), repoUrl: "https://github.com/aws/aws-lc-rs" },
  { name: "ChaCha20-Poly1305", hint: t("Encrypts your credentials, your receipts and every backup with a password."), repoUrl: "https://github.com/RustCrypto/AEADs" },
  { name: "SQLCipher", hint: t("Encrypts the whole database."), repoUrl: "https://github.com/sqlcipher/sqlcipher" },
  { name: "SQLite", hint: t("The database that holds your transactions."), repoUrl: "https://github.com/sqlite/sqlite" },
];

/** What the server is built on, with the versions it names. */
export const componentRows = (versions: Record<string, string> = {}): ComponentRow[] =>
  TOOLS.flatMap((tool) => (versions[tool.name] ? [{ ...tool, kind: "tool", version: versions[tool.name] }] : []));
