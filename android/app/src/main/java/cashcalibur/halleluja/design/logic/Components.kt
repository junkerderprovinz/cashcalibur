package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.ServerVersion
import cashcalibur.halleluja.design.words.t

data class Component(val name: String, val version: String, val hint: String, val address: String)

/** What the server is built on, with the versions it names. */
fun componentsOf(known: ServerVersion?): List<Component> = listOfNotNull(
    known.tool("Argon2", t("Stores your password so that nobody can read it."), "https://github.com/RustCrypto/password-hashes"),
    known.tool("aws-lc-rs", t("Handles the cryptography of the database and of HTTPS connections."), "https://github.com/aws/aws-lc-rs"),
    known.tool("ChaCha20-Poly1305", t("Encrypts your credentials, your receipts and every backup with a password."), "https://github.com/RustCrypto/AEADs"),
    known.tool("SQLCipher", t("Encrypts the whole database."), "https://github.com/sqlcipher/sqlcipher"),
    known.tool("SQLite", t("The database that holds your transactions."), "https://github.com/sqlite/sqlite"),
)

private fun ServerVersion?.tool(name: String, hint: String, address: String) = this?.parts?.get(name)?.let { Component(name, it, hint, address) }
