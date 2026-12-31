mod common;

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use axum::http::StatusCode;
use common::{Client, named};
use serde_json::{Value, json};
use zip::ZipArchive;

const PHOTO: &[u8] = b"\xff\xd8\xff\xe0 a photo";
const PAPER: &[u8] = b"%PDF-1.7 a paper";

/// Everything in the folder of a year, by name.
async fn folder(client: &Client, year: i32) -> BTreeMap<String, Vec<u8>> {
    let (status, head, bytes) = client.full("GET", &format!("/tax.zip?year={year}"), "", vec![]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(head["content-disposition"], format!("attachment; filename=\"cashcalibur-steuer-{year}.zip\""));
    unpacked(bytes)
}

fn unpacked(bytes: Vec<u8>) -> BTreeMap<String, Vec<u8>> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut files = BTreeMap::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).unwrap();
        let mut bytes = vec![];
        file.read_to_end(&mut bytes).unwrap();
        files.insert(file.name().unwrap().to_string(), bytes);
    }
    files
}

fn table(files: &BTreeMap<String, Vec<u8>>, name: &str) -> Vec<String> {
    let text = String::from_utf8(files[name].clone()).unwrap();
    text.strip_prefix('\u{feff}').expect("a mark that Excel reads the letters by").lines().skip(1).map(str::to_owned).collect()
}

async fn add(client: &Client, name: &str, amount: i64, day: &str, category: &str) -> Value {
    let account = client.account("Giro").await["id"].clone();
    client.act(json!({ "do": "addBooking", "account": account, "name": name, "amount": amount, "day": day, "category": category })).await
}

async fn attach(client: &Client, id: &Value, file: &[u8]) {
    let (status, _) = client.raw("PUT", &format!("/bookings/{}/receipt", id.as_str().unwrap()), file.to_vec()).await;
    assert_eq!(status, StatusCode::OK);
}

/// Changes the mark of a category or of one of its subcategories.
async fn gather(client: &Client, category: &str, sub: Option<&str>, on: bool) {
    let mut to = named(&client.state().await["categories"], category);
    for part in to["subs"].as_array_mut().unwrap() {
        part["was"] = part["name"].clone();
        if sub == part["name"].as_str() {
            part["tax"] = json!(on);
        }
    }
    if sub.is_none() {
        to["tax"] = json!(on);
    }
    client.act(json!({ "do": "putCategory", "was": category, "category": to })).await;
}

fn says(id: &Value, tax: Value) -> Value {
    json!({ "do": "patchBooking", "id": id, "tax": tax })
}

#[tokio::test]
async fn the_folder_holds_the_list_the_sums_and_the_receipts_of_a_year() {
    let client = Client::on_disk().begun().await.locked("ein langes Wort").await;
    let painter = add(&client, "Maler: Müller/Söhne", -119_000, "2026-03-04", "Wohnen").await;
    let desk = add(&client, "=Schreibtisch", -24_950, "2026-02-01", "Freizeit").await;
    add(&client, "Kino", -1200, "2026-02-02", "Freizeit").await;
    add(&client, "Miete", -89_000, "2025-12-31", "Wohnen").await;
    client.act(json!({ "do": "patchBooking", "id": painter, "note": "Flur" })).await;
    attach(&client, &painter, PHOTO).await;
    attach(&client, &desk, PAPER).await;
    gather(&client, "Wohnen", None, true).await;
    client.act(says(&desk, json!(true))).await;

    let files = folder(&client, 2026).await;
    let list = table(&files, "Buchungen.csv");
    assert_eq!(
        list,
        [
            "001;2026-03-04;Maler: Müller/Söhne;-1190,00;-1190,00;Wohnen;;Giro;Flur;001 2026-03-04 Maler Müller Söhne.jpg",
            "002;2026-02-01;'=Schreibtisch;-249,50;-249,50;Freizeit;;Giro;;002 2026-02-01 =Schreibtisch.pdf",
        ]
    );
    assert_eq!(table(&files, "Summen.csv"), ["Wohnen;;1;-1190,00;", "Freizeit;;1;-249,50;"]);
    assert_eq!(files["Belege/001 2026-03-04 Maler Müller Söhne.jpg"], PHOTO);
    assert_eq!(files["Belege/002 2026-02-01 =Schreibtisch.pdf"], PAPER);
    assert_eq!(files.len(), 4);

    let last = folder(&client, 2025).await;
    assert_eq!(table(&last, "Buchungen.csv"), ["001;2025-12-31;Miete;-890,00;-890,00;Wohnen;;Giro;;"]);
    assert_eq!(folder(&client, 2024).await.len(), 2);
}

#[tokio::test]
async fn the_folder_is_in_the_language_of_the_request() {
    let client = Client::on_disk().begun().await;
    let account = client.account("Giro").await["id"].clone();
    let rent = json!({ "do": "addBooking", "account": account, "name": "???", "amount": -119_050, "day": "2026-03-04", "category": "Wohnen", "sub": "Miete" });
    let rent = client.act(rent).await;
    let lamp = client.act(json!({ "do": "addBooking", "account": account, "name": "Lampe", "amount": -1200, "day": "2026-03-05" })).await;
    attach(&client, &rent, PHOTO).await;
    for id in [&rent, &lamp] {
        client.act(says(id, json!(true))).await;
    }

    let (_, head, bytes) = client.asking("GET", "/tax.zip?year=2026", &[("accept-language", "fr, en-GB;q=0.9, de;q=0.8")], vec![]).await;
    assert_eq!(head["content-disposition"], "attachment; filename=\"cashcalibur-tax-2026.zip\"");
    let files = unpacked(bytes);
    assert_eq!(files.keys().collect::<Vec<_>>(), ["Receipts/001 2026-03-04 Receipt.jpg", "Totals.csv", "Transactions.csv"]);
    let whole = |name: &str| String::from_utf8(files[name].clone()).unwrap();
    assert_eq!(
        whole("Transactions.csv"),
        "\u{feff}No.,Date,Name,Amount,Full amount,Category,Subcategory,Account,Note,Receipt\n\
         001,2026-03-04,???,-1190.50,-1190.50,Housing,Rent,Giro,,001 2026-03-04 Receipt.jpg\n\
         002,2026-03-05,Lampe,-12.00,-12.00,No category,,Giro,,\n"
    );
    assert_eq!(
        whole("Totals.csv"),
        "\u{feff}Category,Subcategory,Transactions,Total,Of which\nHousing,,1,-1190.50,\nHousing,Rent,1,,-1190.50\nNo category,,1,-12.00,\n"
    );
}

#[tokio::test]
async fn a_booking_can_say_no_to_its_category_and_go_by_it_again() {
    let client = Client::on_disk().begun().await;
    let rent = add(&client, "Miete", -89_000, "2026-12-01", "Wohnen").await;
    gather(&client, "Wohnen", None, true).await;
    assert_eq!(named(&client.state().await["categories"], "Wohnen")["tax"], true);
    let listed = async || table(&folder(&client, 2026).await, "Buchungen.csv").len();
    assert_eq!(listed().await, 1);

    let no = client.act(says(&rent, json!(false))).await;
    assert_eq!((no, client.booking("Miete").await["tax"].clone(), listed().await), (Value::Null, json!(false), 0));
    client.act(says(&rent, Value::Null)).await;
    assert_eq!((client.booking("Miete").await["tax"].clone(), listed().await), (Value::Null, 1));

    client.act(json!({ "do": "patchBooking", "id": rent, "aside": true })).await;
    assert_eq!(listed().await, 0, "what is no spending does not come along with its category");
    client.act(says(&rent, json!(true))).await;
    assert_eq!(listed().await, 1);
}

#[tokio::test]
async fn a_marked_subcategory_counts_without_the_others() {
    let client = Client::on_disk().begun().await;
    let account = client.account("Giro").await["id"].clone();
    for (sub, amount) in [("Miete", -89_000), ("Internet", -3995)] {
        client.act(json!({ "do": "addBooking", "account": account, "name": sub, "amount": amount, "category": "Wohnen", "sub": sub })).await;
    }
    gather(&client, "Wohnen", Some("Internet"), true).await;
    let files = folder(&client, 2026).await;
    assert_eq!(table(&files, "Summen.csv"), ["Wohnen;;1;-39,95;", "Wohnen;Internet;1;;-39,95"]);

    let was = named(&client.state().await["categories"], "Wohnen");
    let old = json!({ "name": "Wohnen", "hue": was["hue"], "subs": [{ "name": "Miete", "was": "Miete" }, { "name": "Netz", "was": "Internet" }] });
    client.act(json!({ "do": "putCategory", "was": "Wohnen", "category": old })).await;
    assert_eq!(table(&folder(&client, 2026).await, "Summen.csv"), ["Wohnen;;1;-39,95;", "Wohnen;Netz;1;;-39,95"], "a page from before leaves the mark");
    gather(&client, "Wohnen", Some("Netz"), false).await;
    assert_eq!(table(&folder(&client, 2026).await, "Summen.csv"), Vec::<String>::new());
}

#[tokio::test]
async fn money_back_lowers_the_sum_of_what_it_belongs_to() {
    let client = Client::on_disk().begun().await;
    let desk = add(&client, "Schreibtisch", -24_900, "2026-11-01", "Freizeit").await;
    let back = add(&client, "Möbelhaus", 4900, "2026-12-01", "Freizeit").await;
    client.act(json!({ "do": "linkRefund", "id": back, "to": desk })).await;
    client.act(says(&desk, json!(true))).await;
    assert_eq!(table(&folder(&client, 2026).await, "Summen.csv"), ["Freizeit;;2;-200,00;"]);
    assert_eq!(client.refused(says(&back, json!(false))).await, "refund_follows");
}

#[tokio::test]
async fn the_parts_of_a_booking_count_on_their_own() {
    let client = Client::on_disk().begun().await;
    let id = add(&client, "Baumarkt", -10_000, "2026-12-01", "Freizeit").await;
    attach(&client, &id, PHOTO).await;
    gather(&client, "Wohnen", None, true).await;
    client
        .act(json!({ "do": "split", "id": id, "parts": [{ "category": "Wohnen", "amount": 3000 }, { "category": "Wohnen", "sub": "Miete", "amount": 1000 }] }))
        .await;
    let files = folder(&client, 2026).await;
    assert_eq!(
        table(&files, "Buchungen.csv"),
        [
            "001;2026-12-01;Baumarkt;-30,00;-100,00;Wohnen;;Giro;;001 2026-12-01 Baumarkt.jpg",
            "002;2026-12-01;Baumarkt;-10,00;-100,00;Wohnen;Miete;Giro;;001 2026-12-01 Baumarkt.jpg",
        ]
    );
    assert_eq!(table(&files, "Summen.csv"), ["Wohnen;;2;-40,00;", "Wohnen;Miete;1;;-10,00"]);
    assert_eq!(files.keys().filter(|name| name.starts_with("Belege/")).count(), 1);
}

#[tokio::test]
async fn a_folder_nobody_reads_on_holds_up_only_the_next_one_of_the_same_person() {
    let owner = Client::on_disk().begun().await.locked("correct horse").await;
    let mara = owner.invites("Mara", &["Giro"]).await;
    let id = add(&owner, "Maler", -119_000, "2026-03-04", "Wohnen").await;
    let photo: Vec<u8> = PHOTO.iter().copied().chain((0..2_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8)).collect();
    attach(&owner, &id, &photo).await;
    for who in [&owner, &mara] {
        who.act(says(&id, json!(true))).await;
    }
    let stalled = owner.opened("/tax.zip?year=2026").await;
    folder(&mara, 2026).await;
    let second = folder(&owner, 2026);
    tokio::pin!(second);
    assert!(tokio::time::timeout(std::time::Duration::from_millis(300), &mut second).await.is_err());
    drop(stalled);
    assert_eq!(second.await.len(), 3);
}

#[tokio::test]
async fn long_names_end_before_they_fill_the_folder() {
    let client = Client::on_disk().begun().await;
    let long = "x".repeat(200);
    let giro = client.account("Giro").await["id"].clone();
    let rename = |name: &str| json!({ "do": "patchAccount", "id": giro, "name": name });
    assert_eq!(client.refused(rename(&format!("{long}x"))).await, "text_too_long");
    let id = add(&client, &long, -119_000, "2026-03-04", "Wohnen").await;
    attach(&client, &id, PHOTO).await;
    client.act(says(&id, json!(true))).await;
    client.act(rename(&long)).await;

    let files = folder(&client, 2026).await;
    let row = &table(&files, "Buchungen.csv")[0];
    assert_eq!(row.matches(&long).count(), 2);
    assert!(row.len() < 600, "{row}");
    let receipt = files.keys().find(|name| name.ends_with(".jpg")).unwrap();
    assert!(receipt.len() < 100, "{receipt}");
}

#[tokio::test]
async fn a_receipt_that_cannot_be_read_leaves_the_rest_whole() {
    let client = Client::on_disk().begun().await;
    let id = add(&client, "Maler", -119_000, "2026-03-04", "Wohnen").await;
    attach(&client, &id, PHOTO).await;
    client.act(says(&id, json!(true))).await;
    let receipts = client.folder.as_ref().unwrap().path().join("receipts");
    for file in std::fs::read_dir(receipts).unwrap() {
        std::fs::write(file.unwrap().path(), b"broken").unwrap();
    }
    let files = folder(&client, 2026).await;
    assert!(table(&files, "Buchungen.csv")[0].ends_with(";nicht lesbar"));
    assert_eq!(files.len(), 2);
}

#[tokio::test]
async fn everybody_gathers_for_themselves_and_from_what_they_see() {
    let open = Client::on_disk().begun().await;
    let shared = add(&open, "Maler", -119_000, "2026-03-04", "Wohnen").await;
    let owner = open.locked("ein langes Wort").await;
    let mara = owner.invites("Mara", &["Giro"]).await;
    let kim = owner.invites("Kim", &[]).await;
    gather(&owner, "Wohnen", None, true).await;
    mara.act(says(&shared, json!(false))).await;

    assert_eq!(table(&folder(&owner, 2026).await, "Buchungen.csv").len(), 1);
    assert_eq!(owner.booking("Maler").await["tax"], Value::Null);
    for other in [&mara, &kim] {
        assert_eq!(named(&other.state().await["categories"], "Wohnen")["tax"], Value::Null);
        assert_eq!(table(&folder(other, 2026).await, "Buchungen.csv"), Vec::<String>::new());
    }
    gather(&kim, "Wohnen", None, true).await;
    assert_eq!(table(&folder(&kim, 2026).await, "Buchungen.csv"), Vec::<String>::new());
    assert_eq!(kim.refused(says(&shared, json!(true))).await, "not_found");
    assert_eq!(owner.guest().raw("GET", "/tax.zip?year=2026", vec![]).await.0, StatusCode::UNAUTHORIZED);

    let marks = |db: &rusqlite::Connection| {
        db.query_row("SELECT (SELECT count(*) FROM tax_category) || (SELECT count(*) FROM tax_booking)", [], |r| r.get::<_, String>(0)).unwrap()
    };
    assert_eq!(marks(&owner.app.db()), "21");
    for person in [&mara, &kim] {
        let id = person.id().await;
        owner.act(json!({ "do": "dropPerson", "person": id })).await;
    }
    assert_eq!(marks(&owner.app.db()), "10");
}

#[tokio::test]
async fn only_the_own_part_of_a_common_expense_counts() {
    let owner = Client::on_disk().begun().await.locked("ein langes Wort").await;
    let mara = owner.invites("Mara", &[]).await;
    let id = add(&owner, "Maler", -10_000, "2026-12-01", "Wohnen").await;
    owner.act(says(&id, json!(true))).await;
    let parts = json!([{ "person": owner.id().await, "amount": 6000 }, { "person": mara.id().await, "amount": 4000 }]);
    owner.act(json!({ "do": "putCommon", "id": id, "with": parts })).await;
    assert_eq!(table(&folder(&owner, 2026).await, "Buchungen.csv"), ["001;2026-12-01;Maler;-60,00;-100,00;Wohnen;;Giro;;"]);
}

#[tokio::test]
async fn marks_come_back_with_what_they_were_on() {
    let client = Client::on_disk().begun().await;
    let id = add(&client, "Maler", -119_000, "2026-03-04", "Wohnen").await;
    gather(&client, "Wohnen", None, true).await;
    client.act(says(&id, json!(false))).await;
    for command in [json!({ "do": "deleteBooking", "id": id }), json!({ "do": "deleteCategory", "name": "Wohnen", "to": null })] {
        let done = client.ok("POST", "/do", json!({ "since": 0, "command": command })).await;
        client.act(json!({ "do": "undo", "id": done["undo"] })).await;
    }
    assert_eq!(client.booking("Maler").await["tax"], false);
    assert_eq!(named(&client.state().await["categories"], "Wohnen")["tax"], true);
}
