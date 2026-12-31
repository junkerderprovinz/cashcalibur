package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.words.t

fun guaranteeSaid(until: String): String = if (until < Now.today) t("Warranty ended on {day}", "day" to farDay(until)) else t("Warranty until {day}", "day" to farDay(until))
