package com.kanhaji.singularity.feature.terminal.ui.view

import com.google.common.truth.Truth.assertThat
import org.junit.Test

class TerminalKeyMapperTest {

    @Test
    fun modifierCycle_transitionsOffLatchedLockedOff() {
        val s1 = ModifierKeyState.OFF.cycle()
        val s2 = s1.cycle()
        val s3 = s2.cycle()
        assertThat(s1).isEqualTo(ModifierKeyState.LATCHED)
        assertThat(s2).isEqualTo(ModifierKeyState.LOCKED)
        assertThat(s3).isEqualTo(ModifierKeyState.OFF)
    }

    @Test
    fun keyRows_and_escapeSequenceFor_coverCoreNavigationAndSymbols() {
        assertThat(TerminalKeyMapper.coreKeysRow).hasSize(8)
        assertThat(TerminalKeyMapper.secondaryKeysRow).containsAtLeast(
            TerminalExtraKey.HOME,
            TerminalExtraKey.DASH,
            TerminalExtraKey.COLON
        )
        assertThat(TerminalKeyMapper.escapeSequenceFor(TerminalExtraKey.ESC)).isEqualTo(byteArrayOf(0x1B))
        assertThat(TerminalKeyMapper.escapeSequenceFor(TerminalExtraKey.UP)).isEqualTo("\u001b[A".toByteArray())
        assertThat(TerminalKeyMapper.escapeSequenceFor(TerminalExtraKey.DASH)).isEqualTo("-".toByteArray())
        assertThat(TerminalKeyMapper.escapeSequenceFor(TerminalExtraKey.COLON)).isEqualTo(":".toByteArray())
        assertThat(TerminalKeyMapper.escapeSequenceFor(TerminalExtraKey.CTRL)).isNull()
    }
}
