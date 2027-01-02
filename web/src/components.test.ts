import { expect, test } from "vitest";
import { componentRows } from "./components.ts";

const PARTS = { "Argon2": "0.6.0", "ChaCha20-Poly1305": "0.11.0", "SQLCipher": "4.10.0", "SQLite": "3.54.1", "aws-lc-rs": "1.20.0" };

test("everything that encrypts or keeps the data is listed from A to Z", () =>
  expect(componentRows(PARTS).map((r) => `${r.name} ${r.version}`)).toEqual(["Argon2 0.6.0", "aws-lc-rs 1.20.0", "ChaCha20-Poly1305 0.11.0", "SQLCipher 4.10.0", "SQLite 3.54.1"]));
test("a part the server does not name is left out", () => expect(componentRows({ "SQLite": "3.54.1" }).map((r) => r.name)).toEqual(["SQLite"]));
test("nothing is listed until the server answers", () => expect(componentRows(undefined)).toEqual([]));
