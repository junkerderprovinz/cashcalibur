package cashcalibur.halleluja.design.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import cashcalibur.halleluja.design.ui.Card
import cashcalibur.halleluja.design.ui.SheetFrame
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTheme

@Composable
fun NewsWindow() = SheetFrame(t("What's new")) {
    Card("1.0.0", place = 0) {
        Column(verticalArrangement = Arrangement.spacedBy(GlimMetrics.space4)) {
            Point(t("Accounts at banks, exchanges and wallets, and cash by hand"))
            Point(t("What's still free until payday, right on the overview"))
            Point(t("Contracts in any rhythm, with a look at the next three months"))
            Point(t("Split transactions and match refunds with what you bought"))
            Point(t("Savings goals, loans with one-off repayments and collections for everything that belongs together"))
        }
    }
}

@Composable
internal fun Point(text: String) = Row(horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space5)) {
    GlimText("\u2022", Modifier.clearAndSetSemantics {}, color = GlimTheme.colors.stoneTextSub)
    GlimText(text)
}
