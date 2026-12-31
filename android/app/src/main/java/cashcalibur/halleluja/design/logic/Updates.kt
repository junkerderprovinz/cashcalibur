package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.ServerVersion

/** How the server stands to the newest version. */
enum class Freshness { Checking, Failed, Unchecked, Current, Behind }

fun freshnessOf(known: ServerVersion?, checking: Boolean, failed: Boolean): Freshness = when {
    checking -> Freshness.Checking
    failed -> Freshness.Failed
    known?.newest == null || known.checkedAt == null -> Freshness.Unchecked
    known.newest == known.version -> Freshness.Current
    else -> Freshness.Behind
}
