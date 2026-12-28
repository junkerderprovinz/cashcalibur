mod common;

use common::{Client, named};
use serde_json::{Value, json};

#[tokio::test]
async fn names_are_unique_whatever_their_case() {
    let c = Client::new().await;
    assert_eq!(c.refused(json!({ "do": "putCategory", "category": { "name": "wohnen", "hue": 1, "subs": [] } })).await, "name_taken");
    assert_eq!(
        c.refused(json!({ "do": "putCategory", "category": { "name": "Neu", "hue": 1, "subs": [{ "name": "A" }, { "name": "a" }] } })).await,
        "subcategory_twice"
    );
    assert_eq!(c.refused(json!({ "do": "putCategory", "category": { "name": " ", "hue": 1, "subs": [] } })).await, "name_missing");
}

#[tokio::test]
async fn a_removed_subcategory_leaves_its_bookings_with_the_category() {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Hausverwaltung Lindenhof;-890,00"]).await;
    c.act(json!({ "do": "putCategory", "was": "Wohnen", "category": { "name": "Wohnen", "hue": "#336699", "subs": [{ "name": "Internet", "was": "Internet" }] }, "dropped": ["Miete"] })).await;
    let b = c.booking("Hausverwaltung Lindenhof").await;
    assert_eq!((&b["category"], &b["sub"]), (&json!("Wohnen"), &Value::Null));
    assert_eq!(named(&c.state().await["categories"], "Wohnen")["hue"], "#336699");
}

#[tokio::test]
async fn an_idea_follows_its_category_to_where_the_bookings_go() {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Zirkus Bellini;-30,00"]).await;
    c.app.db().execute("UPDATE booking SET looked = 1, idea_id = (SELECT id FROM category WHERE name = 'Kino')", []).unwrap();
    c.act(json!({ "do": "putCategory", "was": "Freizeit", "category": { "name": "Freizeit", "hue": 1, "subs": [] }, "dropped": ["Kino"] })).await;
    assert_eq!(c.booking("Zirkus Bellini").await["idea"], json!({ "category": "Freizeit" }));
    c.act(json!({ "do": "deleteCategory", "name": "Freizeit", "to": { "category": "Wohnen" } })).await;
    assert_eq!(c.booking("Zirkus Bellini").await["idea"], json!({ "category": "Wohnen" }));
}

#[tokio::test]
async fn a_new_category_says_which_bookings_fit_it() {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Tauchschule Nord;-50,00", "02.12.2026;Tauchschule Nord;-50,00", "03.12.2026;Kiosk;-2,00"]).await;
    let hits = c.act(json!({ "do": "putCategory", "category": { "name": "Hobby", "hue": 1, "words": "Tauchschule, Angeln", "subs": [] } })).await;
    assert_eq!(hits, json!([{ "name": "Tauchschule Nord", "category": "Hobby", "count": 2 }]));
    assert_eq!(c.booking("Tauchschule Nord").await["category"], Value::Null, "the user decides first");
    c.act(json!({ "do": "sortIn", "hits": hits })).await;
    assert_eq!(c.booking("Tauchschule Nord").await["category"], "Hobby");
}

#[tokio::test]
async fn bookings_of_a_deleted_category_go_where_the_user_says() {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Hausverwaltung Lindenhof;-890,00", "02.12.2026;REWE;-20,00"]).await;
    let to = json!({ "category": "Freizeit", "sub": "Kino" });
    assert_eq!(c.act(json!({ "do": "deleteCategory", "name": "Wohnen", "to": to })).await, json!({ "all": 1, "open": 0 }));
    assert_eq!(c.booking("Hausverwaltung Lindenhof").await["sub"], "Kino");
    assert_eq!(c.act(json!({ "do": "deleteCategory", "name": "Lebensmittel", "to": null })).await, json!({ "all": 1, "open": 1 }));
    assert_eq!(c.act(json!({ "do": "deleteCategory", "name": "Freizeit", "to": "auto" })).await, json!({ "all": 1, "open": 1 }));
    assert_eq!(c.refused(json!({ "do": "deleteCategory", "name": "Einkommen", "to": null })).await, "category_fixed");
}

#[tokio::test]
async fn a_limit_is_set_and_lifted() {
    let c = Client::new().await;
    c.act(json!({ "do": "limit", "category": "Freizeit", "limit": 7000 })).await;
    assert_eq!(named(&c.state().await["categories"], "Freizeit")["limit"], 7000);
    c.act(json!({ "do": "limit", "category": "Freizeit", "limit": null })).await;
    assert_eq!(named(&c.state().await["categories"], "Freizeit")["limit"], Value::Null);
}

#[tokio::test]
async fn categories_taken_along_later_stand_before_the_fixed_ones() {
    let c = Client::new().await;
    c.act(json!({ "do": "addCategories", "categories": [{ "name": "Haustier", "hue": 3, "subs": [{ "name": "Futter" }] }, { "name": "Wohnen", "hue": 1, "subs": [] }] })).await;
    let state = c.state().await;
    let names: Vec<&str> = state["categories"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Wohnen", "Lebensmittel", "Freizeit", "Haustier", "Einkommen", "Ersparnisse", "Umbuchung"]);
}

#[tokio::test]
async fn bookings_from_before_the_first_categories_are_sorted_into_them() {
    let c = Client::stranger();
    c.act(json!({ "do": "addAccount", "name": "Giro" })).await;
    c.import(
        "Giro",
        &["15.10.2026;Nordwerk Lohn;2.000,00", "15.11.2026;Nordwerk Lohn;2.000,00", "15.12.2026;Nordwerk Lohn;2.000,00", "16.12.2026;Rewe;-20,00"],
    )
    .await;
    c.act(json!({ "do": "start", "categories": common::categories() })).await;
    assert_eq!(c.booking("Nordwerk Lohn").await["category"], "Einkommen");
    assert_eq!(c.booking("Rewe").await["category"], "Lebensmittel");
    let state = c.state().await;
    assert!(state["upcoming"].to_string().contains("Nordwerk Lohn"), "{}", state["upcoming"]);
}

#[tokio::test]
async fn categories_rules_and_contracts_are_the_same_ones_under_a_new_name() {
    let c = Client::new().await;
    c.act(json!({ "do": "putRule", "words": ["Lichtspiel"], "place": { "category": "Freizeit" }, "old": false })).await;
    c.act(json!({ "do": "putRule", "words": ["Kiosk"], "place": { "category": "Wohnen" }, "old": false })).await;
    c.act(json!({ "do": "putContract", "contract": { "name": "Verein", "amount": 1500, "day": 4, "from": "2026-12", "category": "Freizeit" } })).await;
    let before = c.state().await;
    c.act(json!({ "do": "putCategory", "was": "Freizeit", "category": { "name": "Hobby", "hue": 1, "subs": [] } })).await;
    c.act(json!({ "do": "putRule", "words": ["Kino"], "place": { "category": "Hobby" }, "old": false, "was": "Lichtspiel" })).await;
    let mut contract = named(&before["contracts"], "Verein");
    (contract["name"], contract["category"]) = (json!("Sportverein"), json!("Hobby"));
    c.act(json!({ "do": "putContract", "was": "Verein", "contract": contract })).await;
    let after = c.state().await;
    for (what, was, is) in [("categories", "Freizeit", "Hobby"), ("rules", "Lichtspiel", "Kino"), ("contracts", "Verein", "Sportverein")] {
        let id = named(&before[what], was)["id"].clone();
        assert!(id.is_string(), "{what}: {id}");
        assert_eq!(named(&after[what], is)["id"], id, "{what}");
    }
}

#[tokio::test]
async fn a_window_from_before_leaves_the_subcategories_of_another_device_alone() {
    let c = Client::new().await;
    let subs = async || {
        let list = named(&c.state().await["categories"], "Freizeit")["subs"].clone();
        list.as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    let put = |subs: Value, dropped: Value| json!({ "do": "putCategory", "was": "Freizeit", "category": { "name": "Freizeit", "hue": 1, "subs": subs }, "dropped": dropped });
    let cinema = json!({ "name": "Kino", "was": "Kino" });
    c.act(put(json!([{ "name": "Theater" }, cinema]), json!([]))).await;
    c.import("Giro", &["01.12.2026;Schauspiel;-30,00"]).await;
    c.act(json!({ "do": "sort", "id": c.booking("Schauspiel").await["id"], "place": { "category": "Freizeit", "sub": "Theater" }, "always": false })).await;

    c.act(put(json!([cinema, { "name": "Zoo" }]), json!([]))).await;
    assert_eq!(subs().await, ["Kino", "Zoo", "Theater"]);
    assert_eq!(c.booking("Schauspiel").await["sub"], "Theater");
    c.act(put(json!([{ "name": "Film", "was": "Kino" }]), json!([]))).await;
    c.act(put(json!([cinema]), json!(["Zoo"]))).await;
    assert_eq!(subs().await, ["Film", "Theater"]);
    assert_eq!(c.refused(put(json!([{ "name": "theater", "was": "Film" }]), json!([]))).await, "subcategory_twice");
}

#[tokio::test]
async fn only_a_changed_category_has_the_open_bookings_looked_at_again() {
    let c = Client::new().await;
    c.import("Giro", &["01.12.2026;Zirkus Bellini;-30,00"]).await;
    let looked = || {
        let db = c.app.db();
        db.query_row("SELECT looked FROM booking", [], |r| r.get::<_, bool>(0)).unwrap()
    };
    c.app.db().execute("UPDATE booking SET looked = 1", []).unwrap();
    let put = |hue: i64, words: &str| {
        let subs = json!([{ "name": "Kino", "was": "Kino" }]);
        json!({ "do": "putCategory", "was": "Freizeit", "category": { "name": "Freizeit", "hue": hue, "words": words, "subs": subs } })
    };
    c.act(put(3, "")).await;
    assert!(looked());
    c.act(put(3, "Theater")).await;
    assert!(!looked());
}
