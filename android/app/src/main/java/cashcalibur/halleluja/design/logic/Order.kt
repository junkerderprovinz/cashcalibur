package cashcalibur.halleluja.design.logic

/** The list in the order somebody gave them, as long as it names each of them once. */
fun <T> List<T>.inOrder(order: List<String>, id: (T) -> String): List<T> =
    if (order.size == size && order.toSet() == mapTo(HashSet(), id)) sortedBy { order.indexOf(id(it)) } else this

/** The list with what is at [from] moved to [to]. */
fun <T> List<T>.moved(from: Int, to: Int): List<T> = toMutableList().apply { add(to, removeAt(from)) }
