package com.kaptonia.eravon.app

import org.junit.Assert.assertEquals
import org.junit.Test

class ScanTest {
    @Test
    fun a_picture_with_no_code_read_and_a_code_that_is_not_a_link_are_told_apart() {
        assertEquals("PhoneScanUnread", scanSaid("unread"))
        assertEquals("PhoneScanNotLink", scanSaid("notLink"))
        assertEquals("LgScanned", scanSaid("login"))
    }
}
