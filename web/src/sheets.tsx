import { Show, type Accessor, type JSX } from "solid-js";
import { AccountWindow, BalanceWindow } from "./account-window.tsx";
import { PositionSheet } from "./account-pages.tsx";
import { ImportWindow, UnlockWindow } from "./backups.tsx";
import { BookingBody, BulkSheet, ComingSheet, FilterSheet, FreeSheet, SuggestedSheet } from "./booking-windows.tsx";
import { CancelWindow, NoticeWindow } from "./cancel.tsx";
import { CardsWindow } from "./cards.tsx";
import { CategoryWindow, LimitSheet, SortInWindow } from "./categories.tsx";
import { BankSheet, ConnectSteps, connected } from "./connect.tsx";
import { ContractWindow } from "./contracts.tsx";
import { AddSheet } from "./entry.tsx";
import { GoalWindow } from "./goals.tsx";
import { t } from "./i18n.ts";
import { KiConnect } from "./ki-connect.tsx";
import { KiMonth } from "./ask.tsx";
import { CodesWindow } from "./lock.tsx";
import { LoanWindow } from "./loan-pages.tsx";
import { RangeWindow } from "./monthline.tsx";
import { MoveInWindow } from "./move-in.tsx";
import { InviteWindow, OfferWindow, PersonWindow } from "./people.tsx";
import { SettleWindow, SettledWindow, SharedContractWindow } from "./pot.tsx";
import { CollectWindow, ProjectWindow } from "./projects.tsx";
import { RuleWindow } from "./rules.tsx";
import { News } from "./settings.tsx";
import { state, type Sheet } from "./state.ts";
import { bookingOf, nameOfBooking } from "./store.ts";
import { TaxWindow } from "./tax-window.tsx";
import { SheetFrame, type FrameParts } from "./ui.tsx";
import { WidgetChoice } from "./widget.tsx";

/** A window that goes through several steps without changing its height. */
const steady = (name: () => string) => (p: Accessor<FrameParts>) => <SheetFrame steady title={p().title ?? name()} hint={p().hint} at={p().at ?? p().title ?? ""} back={p().back} foot={p().foot}>{p().body}</SheetFrame>;

function windowOf(sheet: Sheet): JSX.Element {
  switch (sheet.kind) {
    case "free": return <FreeSheet />;
    case "coming": return <ComingSheet id={sheet.id} />;
    case "add": return <AddSheet monthly={sheet.monthly} account={sheet.account} />;
    case "connect": return <ConnectSteps first={sheet.way} bank={sheet.bank} landed={sheet.landed} done={connected} frame={steady(() => "")} />;
    case "ki-connect": return <KiConnect edit={sheet.edit} />;
    case "category": return <CategoryWindow id={sheet.id} assign={sheet.assign} />;
    case "sort-in": return <SortInWindow id={sheet.id} hits={sheet.hits} />;
    case "ki-month": return <KiMonth month={sheet.month} />;
    case "filter": return <FilterSheet />;
    case "widget": return <SheetFrame title={t("The widget shows")}><WidgetChoice /></SheetFrame>;
    case "range": return <RangeWindow />;
    case "news": return <News />;
    case "cards": return <CardsWindow />;
    case "rule": return <RuleWindow id={sheet.id} />;
    case "account": return <AccountWindow id={sheet.id} />;
    case "balance": return <BalanceWindow id={sheet.id} />;
    case "bulk": return <BulkSheet />;
    case "suggested": return <SuggestedSheet />;
    case "booking": return <BookingBody shut id={sheet.id} frame={steady(() => { const b = bookingOf(sheet.id); return b ? nameOfBooking(b) : ""; })} />;
    case "contract": return <ContractWindow name={sheet.id} />;
    case "limit": return <LimitSheet name={sheet.id} />;
    case "goal": return <GoalWindow id={sheet.id} feed={sheet.feed} />;
    case "loan": return <LoanWindow id={sheet.id} />;
    case "project": return <ProjectWindow id={sheet.id} />;
    case "import": return <MoveInWindow />;
    case "tax": return <TaxWindow />;
    case "backups": return <ImportWindow />;
    case "unlock": return <UnlockWindow from={sheet.from} />;
    case "codes": return <CodesWindow had={sheet.had} renewable={sheet.renewable} renewed={sheet.renewed} />;
    case "invite": return <InviteWindow />;
    case "offer": return <OfferWindow id={sheet.id} />;
    case "person": return <PersonWindow id={sheet.id} />;
    case "settle": return <SettleWindow from={sheet.from} to={sheet.to} />;
    case "settled": return <SettledWindow id={sheet.id} />;
    case "cancel": return <CancelWindow name={sheet.id} />;
    case "notice": return <NoticeWindow name={sheet.id} />;
    case "shared": return <SharedContractWindow name={sheet.id} />;
    case "collect": return <CollectWindow id={sheet.id} />;
    case "position": return <PositionSheet id={sheet.id} />;
    case "bank": return <BankSheet name={sheet.id} />;
  }
}
export const Sheets = () => <Show when={state.sheet} keyed>{(sheet) => windowOf(sheet)}</Show>;
