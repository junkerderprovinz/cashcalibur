package cashcalibur.halleluja.design.ui.accounts

import androidx.compose.runtime.Composable
import cashcalibur.halleluja.design.data.Account
import cashcalibur.halleluja.design.data.Bank
import cashcalibur.halleluja.design.data.Landed
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.SheetFrame

@Composable
fun WealthPage() = Paged {}

@Composable
fun AccountPage(id: String) = Paged {}

@Composable
fun ConnectWindow(way: String?, bank: String?, landed: Landed?) = SheetFrame("Connect") {}

@Composable
fun BankWindow(id: String) = SheetFrame("BankCard") {}

@Composable
fun AccountWindow(id: String) = SheetFrame("AccountCard") {}

@Composable
fun BalanceWindow(id: String) = SheetFrame("Balance") {}

@Composable
fun PositionWindow(id: String) = SheetFrame("PositionCard") {}

@Composable
fun ImportWindow() = SheetFrame("Import") {}

/** The way to a bank, step by step. Each step is drawn by [frame], since the first start shows it as a page. */
@Composable
fun ConnectSteps(way: String?, bank: String?, landed: Landed?, onDone: (String) -> Unit, frame: @Composable (FrameParts) -> Unit) = frame(FrameParts("Connect") {})

/** An account to switch on or off, small enough that several fit side by side. */
@Composable
fun AccountChip(a: Account, on: Boolean, onClick: () -> Unit) = Unit

/** An account that leads to its page, small enough that several fit side by side. */
@Composable
fun AccountPocket(a: Account) = Unit

@Composable
fun BankRow(bank: Bank) = Unit

/** Closes the window, says that the bank [name] is connected and goes to the accounts. */
fun Session.connected(name: String) = Unit
