package com.kaptonia.eravon.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ChatLayoutTest {
    private fun day(at: Long) = if (at < 100) "12 月 7 日" else "今天"

    @Test
    fun each_day_opens_with_its_separator_and_the_new_line_sits_before_the_first_unread_row_from_others() {
        val letters = listOf(
            Letter("a", mine = false, at = 10, unread = false, system = false),
            Letter("b", mine = true, at = 20, unread = false, system = false),
            Letter("s", mine = false, at = 200, unread = true, system = true),
            Letter("c", mine = false, at = 210, unread = true, system = false),
            Letter("d", mine = false, at = 220, unread = true, system = false),
        )
        val rows = ChatLayout.arrange(letters, ::day)
        val shape = rows.map {
            when (it) {
                is ChatRow.Day -> "day:" + it.text
                is ChatRow.NewLine -> "new"
                is ChatRow.Item -> letters[it.index].id
            }
        }
        assertEquals(listOf("day:12 月 7 日", "a", "b", "day:今天", "new", "s", "c", "d"), shape)
        assertEquals("the page opens on the new-message line", 4, ChatLayout.stop(rows))
    }

    @Test
    fun with_nothing_new_the_page_opens_on_the_last_letter() {
        val rows = ChatLayout.arrange(listOf(Letter("a", false, 10, false, false), Letter("b", true, 20, false, false)), ::day)
        assertFalse(rows.any { it is ChatRow.NewLine })
        assertEquals(rows.size - 1, ChatLayout.stop(rows))
    }

    @Test
    fun delivery_shows_a_spinner_while_sending_one_tick_when_delivered_two_when_every_recipient_has_it() {
        assertEquals(Ticks.SENDING, ChatLayout.ticks(listOf("sending", "delivered")))
        assertEquals(Ticks.ONE, ChatLayout.ticks(listOf("delivered", "received")))
        assertEquals(Ticks.TWO, ChatLayout.ticks(listOf("received", "received")))
        assertEquals(Ticks.NONE, ChatLayout.ticks(listOf("failed")))
        assertTrue(ChatLayout.failed(listOf("delivered", "failed")))
        assertFalse(ChatLayout.failed(listOf("delivered", "received", "sending")))
    }

    @Test
    fun the_member_row_puts_me_first_then_buyer_seller_judge() {
        val seats = listOf("judge" to false, "seller" to true, "buyer" to false)
        assertEquals(listOf(1, 2, 0), ChatLayout.order(seats))
    }
}
