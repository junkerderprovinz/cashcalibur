<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/cashcalibur-banner-dark.png">
    <img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/cashcalibur-banner.png" alt="CashCalibur" width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/junkerderprovinz/cashcalibur/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/junkerderprovinz/cashcalibur/ci.yml?branch=main&label=Build&style=for-the-badge&logo=githubactions&logoColor=white" alt="Build" height="36"></a>&nbsp;
  <a href="https://github.com/junkerderprovinz/cashcalibur/actions/workflows/style.yml"><img src="https://img.shields.io/github/actions/workflow/status/junkerderprovinz/cashcalibur/style.yml?branch=main&label=Style&style=for-the-badge&logo=githubactions&logoColor=white" alt="Style" height="36"></a>&nbsp;
  <a href="https://hub.docker.com/r/junkerderprovinz/cashcalibur"><img src="https://img.shields.io/docker/pulls/junkerderprovinz/cashcalibur?style=for-the-badge&logo=docker&logoColor=white&label=Pulls&color=1d99f3" alt="Docker Pulls" height="36"></a>&nbsp;
  <a href="https://github.com/junkerderprovinz/cashcalibur/pkgs/container/cashcalibur"><img src="https://img.shields.io/badge/Arch-amd64%20%7C%20arm64-success?style=for-the-badge&logo=linux&logoColor=white" alt="Arch" height="36"></a>&nbsp;
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/Language-Rust-000000?style=for-the-badge&logo=rust&logoColor=white" alt="Rust" height="36"></a>&nbsp;
  <a href="https://www.solidjs.com"><img src="https://img.shields.io/badge/Framework-Solid-2C4F7C?style=for-the-badge&logo=solid&logoColor=white" alt="Solid" height="36"></a>&nbsp;
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-AGPL--3.0-blue?style=for-the-badge&logo=gnu&logoColor=white" alt="License: AGPL-3.0" height="36"></a>
</p>

<p align="center">
<b>CashCalibur is the most beautiful finance tracker you can host yourself.</b> One look tells you how much is left until payday and what still has to be paid before then. It fetches your accounts from the bank, sorts every transaction, finds your contracts on its own and speaks up before a notice period runs out.
</p>

<p align="center">
Everything stays on your own server, in an encrypted database. Share single accounts with your family and keep the receipt with what you bought. All of it is free.
</p>

<p align="center">
If you like, connect an AI of your own. It explains your month, shows what has got more expensive, suggests categories and tells you where you can save. You can also just ask it something, such as "Will my money last until payday?" It can [run at home on your own Ollama](#8-connect-an-ai), or you pick a cloud service.
</p>

<p align="center">
  <a href="https://groups.google.com/g/arrowloop-testers/about"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/testers.png" alt="Android testers wanted: join the group for the Google Play closed test" width="100%"></a>
</p>

> [!IMPORTANT]
> **Android testers wanted.** The Android app is finished, and you can install the APK below. I still need your help to get it onto Google Play, because Google only lists an app from a new developer account once at least 12 testers have kept it installed for 14 days. If you have an Android phone, open the [tester group](https://groups.google.com/g/arrowloop-testers/about), sign in with the Google account your phone uses and click **Join group**. The link to the test goes up here as soon as Google has checked it. Thank you!

<br>

<p><a id="table-of-contents" href="#table-of-contents"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/table-of-contents-dark.svg"><img src=".github/assets/sections/table-of-contents.svg" alt="Table of Contents" width="100%"></picture></a></p>

1. [Download](#1-download)
2. [Support](#2-support)
3. [What it looks like](#3-what-it-looks-like)
4. [What it does](#4-what-it-does)
5. [How it compares](#5-how-it-compares)
6. [Getting started](#6-getting-started)
7. [With or without a password](#7-with-or-without-a-password)
8. [Connect an AI](#8-connect-an-ai)
9. [Work on it](#9-work-on-it)
10. [How AI is used here](#10-how-ai-is-used-here)

<br>

<p><a id="1-download" href="#1-download"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/1-download-dark.svg"><img src=".github/assets/sections/1-download.svg" alt="1. Download" width="100%"></picture></a></p>

<!-- download-buttons: written by scripts/gen_download_buttons.py -->
<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/group-server-dark.svg"><img src=".github/assets/sections/group-server.svg" alt="Server" width="100%"></picture>
</p>
<p align="center">
  <a href="https://ca.unraid.net/apps?q=cashcalibur"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(-23.082,-20.153,888.064,285.606))" alt="Install from Unraid&#x27;s Community Applications" width="168.773" height="54.278"></a>
  <a href="https://mos-official.net/apps.html?search=CashCalibur"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(890.918,-20.153,888.064,285.606))" alt="Install from the MOS Hub" width="168.773" height="54.278"></a>
  <a href="https://github.com/junkerderprovinz/zimaos-apps#install"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(1804.918,-20.153,888.064,285.606))" alt="Install from the ZimaOS and CasaOS store" width="168.773" height="54.278"></a>
  <a href="https://github.com/junkerderprovinz/umbrel-apps#install"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(2718.918,-20.153,888.064,285.606))" alt="Install from the umbrelOS community app store" width="168.773" height="54.278"></a>
  <br>
  <a href="https://github.com/junkerderprovinz/truenas-apps#cashcalibur"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(3632.918,-20.153,888.064,285.606))" alt="Install on TrueNAS with a ready-made YAML file" width="168.773" height="54.278"></a>
  <a href="#proxmox-ve"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(4546.918,-20.153,888.064,285.606))" alt="Run it on Proxmox VE" width="168.773" height="54.278"></a>
  <a href="#synology"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(5460.918,-20.153,888.064,285.606))" alt="Run it on a Synology NAS" width="168.773" height="54.278"></a>
  <a href="#qnap"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(6374.918,-20.153,888.064,285.606))" alt="Run it on a QNAP NAS" width="168.773" height="54.278"></a>
  <br>
  <a href="#ugreen"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(7288.918,-20.153,888.064,285.606))" alt="Run it on a UGREEN NAS" width="168.773" height="54.278"></a>
  <a href="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/compose.yaml"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(8202.918,-20.153,888.064,285.606))" alt="Download the docker-compose file" width="168.773" height="54.278"></a>
  <a href="https://github.com/junkerderprovinz/cashcalibur/releases/latest"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(9116.918,-20.153,888.064,285.606))" alt="Download the source archive" width="168.773" height="54.278"></a>
</p>
<br>
<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/group-android-dark.svg"><img src=".github/assets/sections/group-android.svg" alt="Android" width="100%"></picture>
</p>
<p align="center">
  <img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(10030.918,-20.153,888.064,285.606))" alt="On Google Play soon" width="168.773" height="54.278">
  <img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(10944.918,-20.153,888.064,285.606))" alt="On F-Droid soon" width="168.773" height="54.278">
  <a href="https://apps.obtainium.imranr.dev/redirect?r=obtainium://app/%7B%22id%22%3A%22cashcalibur.halleluja.design%22%2C%22url%22%3A%22https%3A%2F%2Fgithub.com%2Fjunkerderprovinz%2Fcashcalibur%22%2C%22author%22%3A%22junkerderprovinz%22%2C%22name%22%3A%22CashCalibur%22%7D"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(11858.918,-20.153,888.064,285.606))" alt="Get it on Obtainium" width="168.773" height="54.278"></a>
  <a href="https://github.com/junkerderprovinz/cashcalibur/releases/latest/download/cashcalibur-android.apk"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(12772.918,-20.153,888.064,285.606))" alt="Download the Android app" width="168.773" height="54.278"></a>
</p>
<!-- /download-buttons -->

The Android app needs a CashCalibur server of your own, so set that up first.

<br>

<p><a id="2-support" href="#2-support"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/2-support-dark.svg"><img src=".github/assets/sections/2-support.svg" alt="2. Support" width="100%"></picture></a></p>

<p align="center">
A one-knight job: I build it, keep it running, work through the issues and add what people ask for, until nothing is missing. It is free, with no telemetry, no ads and no paid tier. Forged on evenings and weekends, with heart and stubbornness.
</p>

<p align="center">
If it has earned a place on your server, toss a coin to your knight: it helps cover the costs and keeps the project alive. It also makes this knight's heart beat a little faster. Three ways below, whichever suits you.
</p>

<!-- give-buttons: written by scripts/gen_download_buttons.py -->
<p align="center">
  <a href="https://buymeacoffee.com/junkerderprovinz"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(13686.918,-20.153,888.064,285.606))" alt="Buy me a coffee" width="168.773" height="54.278"></a>
  <a href="https://www.paypal.com/donate/?hosted_button_id=76FVV52TKXTUS"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(14600.918,-20.153,888.064,285.606))" alt="PayPal" width="168.773" height="54.278"></a>
  <a href="https://junkerderprovinz.github.io/junkerderprovinz/"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/download-buttons/buttons.svg?v=e5ef7efa8161#svgView(viewBox(15514.918,-20.153,888.064,285.606))" alt="Donate with crypto" width="168.773" height="54.278"></a>
</p>
<!-- /give-buttons -->

<br>

<p><a id="3-what-it-looks-like" href="#3-what-it-looks-like"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/3-what-it-looks-like-dark.svg"><img src=".github/assets/sections/3-what-it-looks-like.svg" alt="3. What it looks like" width="100%"></picture></a></p>

The transactions and accounts in these pictures are made up.

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/cashcalibur-overview.png"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/cashcalibur-overview-light.png" alt="The overview: what is left until payday, a road with the coming payments, and below it the net worth and a few hints" width="100%"></picture>
  <br>
  The overview shows what you can still spend before payday and which payments wait along the way.
</p>

<br><br>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/cashcalibur-transactions.png"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/cashcalibur-transactions-light.png" alt="The transactions, grouped by day, with the accounts above them" width="100%"></picture>
  <br>
  Every transaction gets a category and a picture, and you can split it, share it or attach the receipt.
</p>

<br><br>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/cashcalibur-contracts.png"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/cashcalibur-contracts-light.png" alt="The contracts with their next dates, and the details of one of them beside the list" width="100%"></picture>
  <br>
  CashCalibur finds contracts in your transactions and tells you when the next payment is due.
</p>

<br><br>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/cashcalibur-insights.png"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/cashcalibur-insights-light.png" alt="The spending of this month as a curve, and the same by category" width="100%"></picture>
  <br>
  Each category is measured against what you usually spend on it.
</p>

<br><br>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/cashcalibur-goals.png"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/cashcalibur-goals-light.png" alt="Savings goals with the amount already saved" width="100%"></picture>
  <br>
  Give your savings a goal and see how far along you are.
</p>

<br><br>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/cashcalibur-shared-pot.png"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/cashcalibur-shared-pot-light.png" alt="A shared pot with what each person paid and who owes whom" width="100%"></picture>
  <br>
  Share costs in a pot, and CashCalibur works out who owes whom.
</p>

<br><br>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/cashcalibur-phones.png"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/screenshots/cashcalibur-phones-light.png" alt="The Android app on three phones, with the transactions, the overview and the insights" width="100%"></picture>
  <br>
  The Android app shows the same as the page in your browser, and it can tell you when money gets tight.
</p>

<br>

<p><a id="4-what-it-does" href="#4-what-it-does"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/4-what-it-does-dark.svg"><img src=".github/assets/sections/4-what-it-does.svg" alt="4. What it does" width="100%"></picture></a></p>

- Fetches your accounts over FinTS, Enable Banking and similar services, from crypto exchanges and from wallet addresses. It also imports bank statements, and you can type in what you spend. FinTS, the way to most German banks, needs a product number of your own. You [apply for it at fints.org](https://www.fints.org/de/hersteller/produktregistrierung) and get it within about three weeks.
- Sorts transactions into your own categories and subcategories, with rules you can change.
- Finds your contracts in the transactions and reminds you before a notice period runs out.
- Follows your savings goals, loans and trips.
- Keeps receipts with their transactions, tells you before a warranty ends and packs a year of tax papers into one file.
- Lets you invite as many people as you like. Each of them signs in on their own and decides who else sees which account.
- Can ask a model on your own Ollama, or a cloud service you choose, to suggest categories, read receipts and answer questions. This is off until you turn it on.
- Comes with a native Android app that has notifications, a home screen widget and a fingerprint lock. You can photograph a receipt right in it.
- Speaks English and German.

<br>

<p><a id="5-how-it-compares" href="#5-how-it-compares"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/5-how-it-compares-dark.svg"><img src=".github/assets/sections/5-how-it-compares.svg" alt="5. How it compares" width="100%"></picture></a></p>

[**Firefly III**](https://www.firefly-iii.org/) and [**Actual**](https://actualbudget.org/) are good choices if you budget in envelopes, which CashCalibur doesn't do, and both have an API for other programs. Contracts stay your job there: Firefly III warns you about an end date once you have entered it, and Actual looks for recurring payments when you ask it to.

The closest counterpart is [**Sure**](https://github.com/we-promise/sure). It finds contracts too, shows what is left until payday, lets you share single accounts and can use a model of your own. CashCalibur is ahead for German accounts and on privacy: it speaks FinTS, encrypts the whole database, reminds you before a notice period ends and packs the tax folder with its receipts. [**Securo**](https://github.com/securo-finance/securo) also fetches from banks, finds contracts and follows savings goals. Both are worth a look.

If you would rather not run a server, [**YNAB**](https://www.ynab.com/) and [**Finanzguru**](https://finanzguru.de/) do that part for you, and each has an app for Android and iPhone. YNAB is made for envelope budgeting. Finanzguru knows its way around German banks and contracts. Your data is then kept by them, and both have a paid plan.

<!-- comparison-table: written by .github/assets/gen-comparison-table.mjs -->
<p><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/comparison/comparison-dark.svg"><img src="https://raw.githubusercontent.com/junkerderprovinz/cashcalibur/main/.github/assets/comparison/comparison.svg" alt="CashCalibur compared with Firefly III, Actual Budget, Sure, Securo, YNAB and Finanzguru on 24 points. CashCalibur has 21 of them. Sure comes closest with 17, then Securo with 14. The same table follows as text." width="100%"></picture></p>

Checked in December 2026 against each project's documentation, source code or website. If something has changed, please open an issue.

<details>
<summary>The table as text</summary>

| | **CashCalibur** | Firefly III | Actual | Sure | Securo | YNAB | Finanzguru |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| **Your data and who gets in** | | | | | | | |
| Runs on your own server | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ |
| Open source | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | ❌ |
| Free, with no paid tier | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | ⚠️ Budgets, export and more than three months of history need Plus. |
| Database encrypted at rest | ✅ The key lies beside it until you set a password. | ❌ | ⚠️ Optional end-to-end encryption covers the synced copy, not the data on your devices. | ⚠️ Access tokens, keys and some personal fields, not the transactions. | ⚠️ Only stored secrets such as AI keys and bank credentials. | ✅ | ✅ |
| Two-factor sign-in | ✅ | ✅ | ⚠️ Only through an OpenID provider. | ✅ | ✅ | ✅ | ⚠️ The app is locked with a PIN, face or fingerprint. |
| Passkeys | ✅ | ❌ | ⚠️ Only through an OpenID provider. | ✅ | ✅ | ❌ | ❓ |
| Several people, each with a sign-in | ✅ | ✅ | ⚠️ Needs an OpenID provider. | ✅ | ✅ | ✅ | ✅ |
| Share single accounts | ✅ | ❌ | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Getting your money in** | | | | | | | |
| Fetches from European banks | ✅ | ✅ | ✅ | ✅ | ✅ | ⚠️ Select banks only. | ✅ |
| FinTS for German banks | ✅ Needs your own FinTS product number. | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ |
| Crypto exchanges and wallets | ✅ | ❌ | ⚠️ Only through community tools. | ✅ | ❌ | ❌ | ⚠️ Some exchanges, such as Bitpanda. |
| CAMT, MT940 and OFX files | ✅ | ⚠️ CAMT.053 only. | ⚠️ CAMT and OFX, no MT940. | ❌ | ⚠️ CAMT and OFX, no MT940. | ⚠️ OFX only. | ❓ |
| Receipts on transactions | ✅ | ✅ | ❌ | ✅ | ✅ | ⚠️ Photos, no PDF. | ❌ |
| **Planning** | | | | | | | |
| Finds contracts by itself | ✅ | ❌ | ⚠️ Searches when you ask it to. | ✅ | ✅ | ❓ | ✅ |
| Reminder before a notice period ends | ✅ | ⚠️ Warns about an end or extension date you enter. | ❌ | ❌ | ❌ | ❓ | ✅ |
| Money left until payday | ✅ | ⚠️ Left to spend from your budgets, per period. | ❌ | ✅ | ⚠️ Forecasts the balance, not tied to payday. | ❌ | ✅ |
| Savings goals | ✅ | ✅ | ⚠️ Through budget templates, an experimental feature. | ✅ | ✅ | ✅ | ❓ |
| Loans | ✅ | ✅ | ⚠️ An off-budget account, no repayment plan. | ✅ | ✅ | ✅ | ⚠️ Remaining debt of a contract. |
| Envelope budgeting | ❌ | ✅ | ✅ | ⚠️ Category budgets with rollover. | ❌ | ✅ | ❓ |
| Tax folder with receipts | ✅ | ❌ | ❌ | ❌ | ⚠️ CSV export for an accountant, without receipts. | ⚠️ CSV export for an accountant, without receipts. | ❌ |
| **Extras and maturity** | | | | | | | |
| Assistant on your own model | ✅ | ❌ | ❌ | ✅ | ✅ | ❌ | ❌ |
| API for other programs | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ❓ |
| Native phone app | ⚠️ Android only so far. On an iPhone you can put the page on your home screen. | ⚠️ Third-party apps only. | ⚠️ iOS beta and community apps. | ⚠️ Basic app, APK from GitHub or TestFlight. | ⚠️ Android only so far. | ✅ | ✅ |
| Published releases | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

✅ yes · ⚠️ with a catch, see the note · ❌ no · ❓ undocumented.

</details>
<!-- /comparison-table -->

<br>

<p><a id="6-getting-started" href="#6-getting-started"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/6-getting-started-dark.svg"><img src=".github/assets/sections/6-getting-started.svg" alt="6. Getting started" width="100%"></picture></a></p>

```sh
docker run -d --name cashcalibur --restart unless-stopped \
  -p 4480:4480 \
  -e TZ=Europe/Berlin \
  -v ./config:/config \
  junkerderprovinz/cashcalibur:latest
```

The image runs on x86 and ARM. On Unraid, install CashCalibur from [Community Applications](https://ca.unraid.net/apps?q=cashcalibur) instead. Every other system has its own way [further down](#other-docker-hosts).

Then open `http://<your server>:4480`. Everything it stores is in `/config`, encrypted with the file `key` in there. Without that file only a backup brings your data back, so keep the two together and the folder private.

| Variable | Default | What it does |
| --- | --- | --- |
| `PORT` | `4480` | Port the server listens on |
| `DATA_DIR` | `/config` | Folder for the database, receipts and backups |
| `TZ` | `UTC` | Your time zone. It decides when a new day begins and when the nightly backup runs |
| `ALLOWED_HOSTS` | | Host names, separated by commas, that may open the app while it has no password |
| `TRUSTED_PROXY` | | IP addresses or networks of your reverse proxy, separated by commas. The app needs them to tell visitors apart |
| `FINTS_PRODUCT` | | Your FinTS product number. You can also enter it in the settings. |

Backups go to `/config/backups` every night. To use another folder, map it into the container before you enter it in the settings. A backup whose database is larger than 256 MB can't be uploaded. Put the file into the backup folder on the server and restore it from the list.

### Other Docker hosts

[compose.yaml](compose.yaml) runs CashCalibur on any Linux server with Docker. Put it in a folder of its own and start it with `docker compose up -d`. The folder `appdata`, which holds everything, is created next to the file.

- **TrueNAS:** paste the [ready-made file](https://github.com/junkerderprovinz/truenas-apps#cashcalibur) under Apps, Discover Apps, Install via YAML.
- **Synology:** see [Synology](#synology) below.
- **QNAP:** see [QNAP](#qnap) below.
- **UGREEN:** see [UGREEN](#ugreen) below.
- **Proxmox:** see [Proxmox VE](#proxmox-ve) below.
- **MOS:** install CashCalibur from the [MOS Hub](https://mos-official.net/apps.html?search=CashCalibur).
- **ZimaOS and CasaOS:** add the [community store](https://github.com/junkerderprovinz/zimaos-apps#install) and install CashCalibur from it.
- **umbrelOS:** add the [community app store](https://github.com/junkerderprovinz/umbrel-apps#install) and install CashCalibur from it.

### Proxmox VE

Proxmox 9.1 and newer turn the image into a container of its own. Without the Docker layer, CashCalibur needs less memory and disk, and Proxmox backs it up together with its container. Your data stays in a folder under `/srv/cashcalibur` on the host. Proxmox still calls this a technology preview. Run it in the shell of the Proxmox host:

```bash
bash <(curl -fsSL https://raw.githubusercontent.com/junkerderprovinz/proxmox-apps/main/image.sh) install cashcalibur
```

To update, run the same line with `update` in place of `install`. It replaces the container and keeps the folder and the address.

Docker works just as well. Create a container with Docker using the Community Scripts and start the compose file in it, as under [Other Docker hosts](#other-docker-hosts):

```bash
bash -c "$(curl -fsSL https://raw.githubusercontent.com/community-scripts/ProxmoxVE/main/ct/docker.sh)"
```

### Synology

In Container Manager (DSM 7.2 or newer), open **Project** and click **Create**. Pick a folder for CashCalibur and upload [compose.yaml](compose.yaml). Container Manager does not create missing folders, so create `appdata` inside that folder in File Station first.

### QNAP

In Container Station, open **Applications** and click **Create**. Paste [compose.yaml](compose.yaml) and point `./appdata` at a share, for example `/share/Container/cashcalibur`.

### UGREEN

In the Docker app of UGOS Pro, open **Project** and click **Create**. Pick a folder for CashCalibur and paste [compose.yaml](compose.yaml).

<sub>The Synology logo is a trademark of Synology Inc. and the QNAP logo a trademark of QNAP Systems, Inc., both registered in Taiwan and other regions.</sub>

<br>

<p><a id="7-with-or-without-a-password" href="#7-with-or-without-a-password"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/7-with-or-without-a-password-dark.svg"><img src=".github/assets/sections/7-with-or-without-a-password.svg" alt="7. With or without a password" width="100%"></picture></a></p>

You can use CashCalibur at home without a password. Until you set one, it only answers under an IP address or a local name such as `server.local` or `server.fritz.box`, which stops other websites from reaching it through your browser. Anyone in your network can still open it, though.

Set a password under Settings > Lock before you make it reachable from outside. That also encrypts the backups, including those already in the backup folder, and seals the file `key`, so that a copy of `/config` opens only with your password or a recovery code. The passwords of people you invite don't open it. If you move the folder to another machine, CashCalibur asks for your password or a recovery code once. CashCalibur recognizes a machine by its mainboard, or by a built-in disk that does not hold `/config`. Without either, and always on Windows, the key stays readable and Settings > Lock says so.

Your recovery codes are on the same page. Each works once. Besides opening a moved folder, one also signs you in when the phone with your authenticator app is gone, and lets you set a new password when you forgot yours. People you invite have codes of their own, which only replace their phone. All of these come along when you restore a backup with a password on another server. Yours no longer open a moved folder there, so make new ones once you are in.

With neither the password nor a recovery code at hand, click "Forgot your password?" and take the code from the container log. Recovery codes made before that stop working, so make new ones afterwards.

If somebody may know your old password, set a new one and turn on "Someone may know my old password" in the window that opens next. CashCalibur makes a backup, encrypts everything with a new key and gives you five new recovery codes in place of the old ones. The app is closed while it does that, usually for a few minutes. Copies of `/config` and backups you keep elsewhere still open with the old password.

The fingerprint or face lock on the same page keeps out curious glances and anyone who picks up your unlocked phone. It does not stop somebody who knows their way around a browser.

To use a domain without a password, list it in `ALLOWED_HOSTS`.

<br>

<p><a id="8-connect-an-ai" href="#8-connect-an-ai"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/8-connect-an-ai-dark.svg"><img src=".github/assets/sections/8-connect-an-ai.svg" alt="8. Connect an AI" width="100%"></picture></a></p>

CashCalibur works without an AI. With one, you get suggestions for transactions that have no category yet, receipts that fill themselves in and answers to your questions. With [Ollama](https://ollama.com) the model runs at home and nobody else sees your transactions.

1. Install Ollama on a computer with a graphics card. Started as an app, it only answers on that same computer, so set the environment variable `OLLAMA_HOST=0.0.0.0` there and restart it. The Ollama container for Docker does that already.
2. Load a model on that computer:

   ```sh
   ollama pull gemma4:12b
   ```

3. In CashCalibur, go to Settings > AI, click **Connect an AI** and pick Ollama. Enter the address of that computer, such as `http://192.168.1.20:11434`, then choose the model. `localhost` doesn't work when CashCalibur runs in a container.

CashCalibur then goes through your older transactions as well. What the AI suggests is listed on the Overview page under "Waiting for you". You can accept all of it at once, and nothing gets a category from it until you do.

I tried both of these on a card with 16 GB, with German questions about made-up transactions and a photographed receipt:

| Model | Graphics memory | How it did |
|---|---|---|
| `gemma4:12b` | about 10 GB | Got every amount right, mostly within three seconds, and read the whole receipt. This is the one I use. |
| `gemma4:e4b` | about 5.5 GB | Just as quick and right about the amounts, but it had no real idea where to save money. On the receipt it got the bottle deposit (Pfand) wrong. |

If you pick another model, it has to understand pictures to read receipts.

Ollama has no password, so never make it reachable from the internet. You don't need to for the Android app either: the app asks your CashCalibur server, and the server asks Ollama.

<br>

<p><a id="9-work-on-it" href="#9-work-on-it"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/9-work-on-it-dark.svg"><img src=".github/assets/sections/9-work-on-it.svg" alt="9. Work on it" width="100%"></picture></a></p>

The server is written in Rust, the web client in Solid with [GlimStone](https://github.com/junkerderprovinz/glimstone).

```sh
cd web && npm ci && npm run build
cd ../server && cargo test
cargo run --example demo   # made-up transactions on http://localhost:4481
```

<br>

<p><a id="10-how-ai-is-used-here" href="#10-how-ai-is-used-here"><picture><source media="(prefers-color-scheme: dark)" srcset=".github/assets/sections/10-how-ai-is-used-here-dark.svg"><img src=".github/assets/sections/10-how-ai-is-used-here.svg" alt="10. How AI is used here" width="100%"></picture></a></p>

One knight builds this, and AI is one of the tools I work with, the same way I work with an editor or a compiler. It helps me write code and documentation and it checks my work, and that saves me a good many evenings. It does not make the decisions, though. I read and understand everything before it ships, and if something here breaks, that is on me and not on the tool.

You do not have to take my word for it. The code is open and every release note is written by hand. The issue tracker shows how problems actually get handled, including the ones I got wrong the first time. If you find something that is not right, open an issue and I will look at it.

<br>

Questions, bugs, ideas or feature requests? Please [open a GitHub issue](https://github.com/junkerderprovinz/cashcalibur/issues).

<sub>The name CashCalibur, its logo and its branding are not covered by the AGPL-3.0 licence of the code: a fork needs its own name and look.</sub>
