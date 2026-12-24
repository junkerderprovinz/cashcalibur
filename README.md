# CoinTriumph

A calm finance tracker for your own server. It shows what is left until payday, where your money goes and which contracts are coming up, on a phone as well as on a desk.

- Fetches accounts over FinTS, Enable Banking and similar services, from crypto exchanges and from wallet addresses. You can also import bank statements or type in what you spend.
- Sorts bookings into your own categories and subcategories, with rules you can change.
- Keeps an eye on contracts, savings goals, loans and trips.
- Shares the accounts you pick with a partner, who gets their own sign-in.
- Can ask a model on your own Ollama, or a cloud service you choose, to suggest categories, read receipts and answer questions. This is off until you turn it on.

The interface is in German for now.

## Run it

There is no published image yet, so build it from this folder:

```sh
docker build -t cointriumph .
docker run -d --name cointriumph -p 4480:4480 -v ./config:/config cointriumph
```

Then open `http://<your server>:4480`. Everything it stores is in `/config`. The file `key` in there opens your bank access, so keep that folder private.

| Variable | Default | What it does |
| --- | --- | --- |
| `PORT` | `4480` | Port the server listens on |
| `DATA_DIR` | `/config` | Folder for the database, receipts and backups |
| `ALLOWED_HOSTS` | | Host names, separated by commas, that may open the app while it has no password |
| `FINTS_PRODUCT` | | Your FinTS product number. You can also enter it in the settings. |

## With or without a password

You can use CoinTriumph at home without a password. Until you set one, it only answers under an IP address or a local name such as `server.local` or `server.fritz.box`, which stops other websites from reaching it through your browser. Anyone in your network can still open it, though.

Set a password under Einstellungen > Sperre before you make it reachable from outside. That also encrypts new backups. To use a domain without a password, list it in `ALLOWED_HOSTS`.

## Work on it

The server is written in Rust, the web client in Solid with [GlimStone](https://github.com/junkerderprovinz/glimstone).

```sh
cd web && npm ci && npm run build
cd ../server && cargo test
cargo run --example demo   # made-up bookings on http://localhost:4481
```

## License

[AGPL-3.0](LICENSE)
