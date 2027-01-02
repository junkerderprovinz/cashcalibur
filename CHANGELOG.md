# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.0.0] - 2027-01-01

### Added

- **What is left until payday.** The overview takes the payments still to come off your balance and lists them along the way.
- **Accounts from the bank.** CashCalibur fetches them over FinTS, Enable Banking and similar services, and from crypto exchanges and wallet addresses. Enable Banking is set up in three guided steps. FinTS needs a [product number of your own](https://www.fints.org/de/hersteller/produktregistrierung), which takes about three weeks.
- **Imports.** It reads CAMT, MT940, OFX, QIF and CSV files, and it can bring over what you collected in another finance app.
- **Contracts.** It finds them in your transactions and reminds you before a notice period runs out.
- **Savings goals, loans, trips and receipts**, along with a tax folder that packs a year of papers into one file.
- **A review of every month and every year** to swipe through.
- **Several people.** Everyone has their own sign-in and decides who sees which account. A shared pot works out who owes whom.
- **An encrypted database** with nightly backups, passkeys and two-factor sign-in. Keep the file `key` together with your data, because without it only a backup brings everything back.
- **An AI of your own, if you want one.** It suggests categories and answers questions, on your Ollama or a cloud service. It is off until you turn it on.
- **A native Android app** for Android 10 and newer, with notifications, a widget, a fingerprint lock and a camera for receipts.

### Design

- **Four sign-in screens** to choose from, light and dark themes and your own accent colour, built with GlimStone 5.5.3.

### Translations

- **English and German**, in the browser and in the app.

[Unreleased]: https://github.com/junkerderprovinz/cashcalibur/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/junkerderprovinz/cashcalibur/releases/tag/v1.0.0
