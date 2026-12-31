package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Booking

/** Money that goes aside every month in the same amount, the account it [lands] on and the newest [booking] of it. */
data class Standing(val key: String, val name: String, val way: String?, val amount: Long, val lands: String, val booking: Booking)
