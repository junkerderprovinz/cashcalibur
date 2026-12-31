package cashcalibur.halleluja.design.ui.contracts

import androidx.compose.runtime.Composable
import cashcalibur.halleluja.design.data.Loan
import cashcalibur.halleluja.design.logic.Standing
import cashcalibur.halleluja.design.ui.FrameParts
import cashcalibur.halleluja.design.ui.Paged
import cashcalibur.halleluja.design.ui.SheetFrame

@Composable
fun ContractsPage() = Paged {}

@Composable
fun GoalsPage() = Paged {}

@Composable
fun LoansPage() = Paged {}

@Composable
fun ContractWindow(id: String) = SheetFrame("ContractCard") {}

@Composable
fun CancelWindow(id: String) = SheetFrame("Cancel") {}

@Composable
fun NoticeWindow(id: String) = SheetFrame("Notice") {}

@Composable
fun GoalWindow(id: String?, feed: String?) = SheetFrame("GoalEdit") {}

@Composable
fun LoanWindow(id: String?) = SheetFrame("LoanEdit") {}

/** The step in a recurring booking's window that says which goal it adds to. */
@Composable
fun goalStep(s: Standing, onDone: () -> Unit): FrameParts = FrameParts("goal") {}

@Composable
fun LoanRow(l: Loan) = Unit
