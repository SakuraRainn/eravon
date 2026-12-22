package com.kaptonia.eravon.app

import org.junit.Assert.assertEquals
import org.junit.Test

class ChainFormTest {
    @Test
    fun what_was_typed_stands_when_the_page_is_made_again_and_not_when_the_dialog_is_opened_again() {
        val ui = Ui()
        ui.addChain = 0L
        val f = ui.chainForm
        f.begin(0, listOf("", ""))
        f.preset = -1
        f.cells = listOf("Mine", "")
        f.presetTyped[1L] = listOf("", "no index")
        ui.chainForm.begin(0, listOf("", ""))
        assertEquals(-1, ui.chainForm.preset)
        assertEquals(listOf("Mine", ""), ui.chainForm.cells)
        assertEquals("no index", ui.chainForm.presetTyped[1L]?.get(1))
        ui.addChain = null
        ui.addChain = 0L
        ui.chainForm.begin(0, listOf("", ""))
        assertEquals(0, ui.chainForm.preset)
        assertEquals(listOf("", ""), ui.chainForm.cells)
        assertEquals(0, ui.chainForm.presetTyped.size)
    }
}
