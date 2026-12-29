use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Extension, State};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::app::App;
use crate::auth::{self, Caller, Refusal, Who};
use crate::error::{Error, Result};
use crate::ids::Id;
use crate::places::Place;
use crate::press::Press;
use crate::state;
use crate::{accounts, backups, bookings, categories, contracts, crossings, goals, keybox, limits, loans, people, pot, projects, receipts, rules, strays, undo, ways};

#[derive(Deserialize)]
pub struct Request {
    #[serde(default)]
    since: i64,
    command: Command,
}

/// What came of a change, together with everything else that is new.
#[derive(Serialize)]
pub struct Answer {
    result: Value,
    /// What takes the change back.
    #[serde(skip_serializing_if = "Option::is_none")]
    undo: Option<String>,
    state: state::State,
}

impl Answer {
    pub fn new(app: &App, who: &Who, since: i64, result: Value) -> Result<Json<Answer>> {
        Answer::undoable(app, who, since, result, None)
    }

    pub fn undoable(app: &App, who: &Who, since: i64, result: Value, undo: Option<String>) -> Result<Json<Answer>> {
        let holds = undo.as_ref().map(|token| undo::holds(&app.db(), token)).transpose()?;
        Ok(Json(Answer { result, undo: undo.filter(|_| holds == Some(true)), state: state::collect(app, who, since)? }))
    }
}

/// Everything a client can change.
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
enum Command {
    Start {
        categories: Vec<categories::Category>,
    },
    AddCategories {
        categories: Vec<categories::Category>,
    },
    PutCategory {
        was: Option<String>,
        category: categories::Category,
        /// Subcategories to delete. One that is named nowhere stays.
        #[serde(default)]
        dropped: Vec<String>,
    },
    DeleteCategory {
        name: String,
        to: Option<categories::To>,
    },
    Limit {
        category: String,
        limit: Option<i64>,
    },

    AddAccount(accounts::New),
    PatchAccount(accounts::Change),
    DeleteAccount {
        id: Id,
        /// Whether contracts that only this account was debited for go too.
        #[serde(default)]
        contracts: bool,
    },
    /// `id` is the account of a bank, `with` the one kept by hand for it.
    JoinAccount {
        id: Id,
        with: Id,
    },
    Balance {
        account: Id,
        balance: i64,
    },
    DropBank {
        name: String,
    },
    /// Whether payments between an own account and one of somebody else are
    /// transfers.
    Crossing {
        account: Id,
        other: Id,
        moves: bool,
    },

    AddBooking(bookings::New),
    PatchBooking(bookings::Change),
    EditBooking(bookings::Edit),
    DeleteBooking {
        id: Id,
    },
    Sort {
        id: Id,
        place: Place,
        always: bool,
    },
    SortMany {
        ids: Vec<Id>,
        place: Place,
    },
    SortIn {
        hits: Vec<categories::Hit>,
    },
    Split {
        id: Id,
        parts: Vec<bookings::Part>,
    },
    Join {
        id: Id,
    },
    LinkRefund {
        id: Id,
        to: Id,
    },
    UnlinkRefund {
        id: Id,
    },

    PutRule {
        words: Vec<String>,
        place: Place,
        old: bool,
        was: Option<String>,
    },
    DeleteRule {
        name: String,
    },

    PutContract {
        was: Option<String>,
        contract: contracts::Contract,
    },
    DeleteContract {
        name: String,
    },
    TakeCandidate {
        name: String,
    },
    DeclineCandidate {
        name: String,
    },
    /// Ties one of the debits that a contract suggests to it.
    TieDebit {
        name: String,
        booking: Id,
    },

    PutLoan {
        loan: loans::Loan,
        now: Option<loans::Now>,
        /// One of the debits that were offered for it.
        debit: Option<loans::Pick>,
    },
    DeleteLoan {
        id: Id,
    },
    PutGoal {
        goal: goals::Goal,
    },
    PayIn {
        id: Id,
        amount: i64,
    },
    DeleteGoal {
        id: Id,
    },
    ShareGoal {
        id: Id,
        with: Vec<Id>,
    },
    LeaveGoal {
        id: Id,
    },
    PutProject {
        project: projects::Project,
    },
    DeleteProject {
        id: Id,
    },

    Prefs {
        patch: Map<String, Value>,
    },
    Ki {
        patch: Map<String, Value>,
    },
    Backups {
        patch: Map<String, Value>,
    },
    Invite {
        name: String,
        sees: Vec<Id>,
    },
    InviteAgain {
        person: Id,
    },
    DropPerson {
        person: Id,
    },
    Assist {
        on: bool,
    },
    PutPerson {
        id: Id,
        name: String,
        /// What is there stays if this is missing.
        picture: Option<people::Picture>,
    },
    Share {
        account: Id,
        with: Vec<Id>,
    },
    /// Whether they want to see an account that was offered to them.
    AnswerOffer {
        account: Id,
        agree: bool,
    },

    PutCommon {
        /// A booking.
        id: Id,
        with: Vec<pot::Share>,
    },
    DeleteCommon {
        id: Id,
    },
    PutCommonContract {
        name: String,
        with: Vec<pot::Share>,
    },
    DeleteCommonContract {
        name: String,
    },
    Settle(pot::Given),
    SettledWith {
        id: Id,
        booking: Id,
    },
    Unsettle {
        id: Id,
    },

    /// Takes back a change of their own.
    Undo {
        id: String,
    },

    /// Several at once, of which all happen or none.
    All {
        commands: Vec<Command>,
    },
}

impl Command {
    /// Whether it lets somebody else see something, or a service outside.
    fn shares(&self, app: &App, who: &Who) -> Result<bool> {
        Ok(match self {
            Command::Invite { .. } | Command::InviteAgain { .. } | Command::Share { .. } | Command::ShareGoal { .. } => true,
            Command::PutCommon { .. } | Command::PutCommonContract { .. } => true,
            Command::Ki { patch } => ["service", "address", "key"].iter().any(|k| patch.get(*k).is_some_and(says)),
            Command::AddAccount(new) => !new.shared.is_empty(),
            Command::PutGoal { goal } => !goal.shared.is_empty(),
            // Whoever sees the one kept by hand sees what the bank has from then on.
            Command::JoinAccount { with, .. } => {
                let sql = "SELECT EXISTS (SELECT 1 FROM account a WHERE id = ? AND holder = ?
                               AND (id IN (SELECT account_id FROM sees) OR id IN (SELECT account_id FROM offer WHERE NOT declined)))";
                app.db().query_row(sql, params![with, who.person], |r| r.get(0))?
            }
            Command::All { commands } => {
                for command in commands {
                    if command.shares(app, who)? {
                        return Ok(true);
                    }
                }
                false
            }
            _ => false,
        })
    }

    /// Whether a slip of the finger does this and it can be taken back.
    fn slips(&self) -> bool {
        use Command::*;
        match self {
            PatchBooking(_) | EditBooking(_) | DeleteBooking { .. } | Sort { .. } | SortMany { .. } | SortIn { .. } | Split { .. } | Join { .. } => true,
            LinkRefund { .. } | UnlinkRefund { .. } | DeleteCategory { .. } | PutRule { .. } | DeleteRule { .. } | DeleteContract { .. } => true,
            TakeCandidate { .. }
            | DeclineCandidate { .. }
            | TieDebit { .. }
            | PutLoan { .. }
            | DeleteLoan { .. }
            | PutGoal { .. }
            | PayIn { .. }
            | DeleteGoal { .. } => true,
            Crossing { .. } | DeleteProject { .. } | DeleteCommon { .. } | DeleteCommonContract { .. } | Unsettle { .. } => true,
            All { commands } => commands.iter().all(Command::slips),
            _ => false,
        }
    }
}

/// Whether a setting is more than emptied.
fn says(value: &Value) -> bool {
    value.as_str().is_some_and(|text| !text.is_empty())
}

pub async fn run(
    State(app): State<App>,
    Extension(who): Extension<Who>,
    caller: Caller,
    press: Press,
    request: std::result::Result<Json<Value>, JsonRejection>,
) -> Result<Json<Answer>, Refusal> {
    let unknown = Error::Invalid("command_unknown");
    let Ok(Json(request)) = request else { return Err(unknown.into()) };
    limits::check(&request["command"])?;
    let request: Request = serde_json::from_value(request).map_err(|_| unknown)?;
    // Somebody may have been signed out while the request was on its way.
    if !auth::is_in(&app, &caller) {
        return Err(Error::SignedOut.into());
    }
    if request.command.shares(&app, &who)? {
        auth::must_be_fresh(&app, &caller)?;
    }
    let (result, fewer, dropped, undo) = press.count(&app, &who, |db| {
        let people = || db.query_row("SELECT count(*) FROM person", [], |r| r.get::<_, i64>(0));
        let before = people()?;
        let undo = if request.command.slips() { Some(undo::record(db, &who)?) } else { None };
        let result = apply(&app, db, &who, request.command)?;
        bookings::follow_purchases(db)?;
        let fewer = db.query_row("SELECT EXISTS (SELECT 1 FROM gone WHERE rev = (SELECT rev FROM clock))", [], |r| r.get::<_, bool>(0))?;
        Ok((result, fewer, people()? < before, undo))
    })?;
    if dropped {
        let app = app.clone();
        // On its own, so that it happens even if the browser hangs up.
        tokio::spawn(async move {
            let _turn = app.sign_in_turn.lock().await;
            keybox::password_gone(&app).await;
        })
        .await?;
    }
    if fewer {
        receipts::tidy(&app).await?;
    }
    Ok(Answer::undoable(&app, &who, request.since, result, undo)?)
}

fn apply(app: &App, db: &Connection, who: &Who, command: Command) -> Result<Value> {
    let today = app.today();
    let nothing = |()| Value::Null;
    Ok(match command {
        Command::Start { categories } => nothing(categories::start(db, categories)?),
        Command::AddCategories { categories } => nothing(categories::add(db, categories)?),
        Command::PutCategory { was, category, dropped } => json!(categories::put(db, who, was.as_deref(), category, &dropped)?),
        Command::DeleteCategory { name, to } => json!(categories::remove(db, who, &name, to)?),
        Command::Limit { category, limit } => nothing(categories::limit(db, &category, limit)?),

        Command::AddAccount(new) => json!(accounts::create(db, new, today)?),
        Command::PatchAccount(change) => nothing(accounts::change(db, change)?),
        Command::DeleteAccount { id, contracts } => nothing(accounts::remove(db, id, contracts, today)?),
        Command::JoinAccount { id, with } => nothing(accounts::join(db, id, with)?),
        Command::Balance { account, balance } => nothing(accounts::correct(db, account, balance, today)?),
        Command::DropBank { name } => nothing(ways::drop_bank(db, who, &name)?),
        Command::Crossing { account, other, moves } => nothing(crossings::put(db, account, other, moves)?),

        Command::AddBooking(new) => json!(bookings::add(db, new, today)?),
        Command::PatchBooking(change) => nothing(bookings::change(db, change)?),
        Command::EditBooking(edit) => nothing(bookings::edit(db, edit)?),
        Command::DeleteBooking { id } => nothing(bookings::remove(db, id)?),
        Command::Sort { id, place, always } => nothing(bookings::sort(db, id, &place, always)?),
        Command::SortMany { ids, place } => json!(bookings::sort_many(db, &ids, &place)?),
        Command::SortIn { hits } => nothing(categories::sort_in(db, &hits)?),
        Command::Split { id, parts } => nothing(bookings::split(db, id, &parts)?),
        Command::Join { id } => nothing(bookings::join(db, id)?),
        Command::LinkRefund { id, to } => nothing(bookings::link_refund(db, id, to)?),
        Command::UnlinkRefund { id } => nothing(bookings::unlink_refund(db, id)?),

        Command::PutRule { words, place, old, was } => json!(rules::put(db, &words, &place, old, was.as_deref())?),
        Command::DeleteRule { name } => nothing(rules::remove(db, &name)?),

        Command::PutContract { was, contract } => nothing(contracts::put(db, was.as_deref(), contract, today)?),
        Command::DeleteContract { name } => nothing(contracts::remove(db, &name)?),
        Command::TakeCandidate { name } => nothing(contracts::take(db, &name, today)?),
        Command::DeclineCandidate { name } => nothing(contracts::decline(db, &name, today)?),
        Command::TieDebit { name, booking } => nothing(strays::tie(db, &name, booking, today)?),

        Command::PutLoan { loan, now, debit } => json!(loans::put(db, loan, now, debit)?),
        Command::DeleteLoan { id } => nothing(loans::remove(db, id)?),
        Command::PutGoal { goal } => json!(goals::put(db, goal)?),
        Command::PayIn { id, amount } => nothing(goals::pay_in(db, id, amount, today)?),
        Command::DeleteGoal { id } => nothing(goals::remove(db, id)?),
        Command::ShareGoal { id, with } => nothing(goals::share(db, id, &with)?),
        Command::LeaveGoal { id } => nothing(goals::leave(db, id)?),
        Command::PutProject { project } => json!(projects::put(db, project)?),
        Command::DeleteProject { id } => nothing(projects::remove(db, id)?),

        Command::Prefs { patch } => nothing(people::prefer(db, who, patch)?),
        Command::Ki { patch } => nothing(people::set_ki(app, db, who, patch)?),
        Command::Backups { patch } => nothing(backups::change(app, db, who, patch)?),
        Command::Invite { name, sees } => json!(people::invite(db, who, &name, &sees, today)?),
        Command::InviteAgain { person } => json!(people::invite_again(db, who, person, today)?),
        Command::DropPerson { person } => nothing(people::drop_person(db, who, person)?),
        Command::Assist { on } => nothing(people::assist(db, who, on)?),
        Command::PutPerson { id, name, picture } => nothing(people::put(db, who, id, &name, picture.as_ref())?),
        Command::Share { account, with } => nothing(people::share(db, account, &with)?),
        Command::AnswerOffer { account, agree } => nothing(people::answer(db, who, account, agree)?),

        Command::PutCommon { id, with } => nothing(pot::put(db, id, &with, today)?),
        Command::DeleteCommon { id } => nothing(pot::remove(db, id)?),
        Command::PutCommonContract { name, with } => nothing(pot::put_contract(db, &name, &with, today)?),
        Command::DeleteCommonContract { name } => nothing(pot::remove_contract(db, &name)?),
        Command::Settle(given) => json!(pot::settle(db, who, &given, today)?),
        Command::SettledWith { id, booking } => nothing(pot::settled_with(db, who, id, booking)?),
        Command::Unsettle { id } => nothing(pot::unsettle(db, who, id)?),

        Command::Undo { id } => nothing(undo::take_back(db, who, &id)?),

        Command::All { commands } => commands.into_iter().map(|c| apply(app, db, who, c)).collect::<Result<Value>>()?,
    })
}
