package com.kanhaji.singularity.feature.terminal.data

import com.google.common.truth.Truth.assertThat
import com.kanhaji.singularity.feature.terminal.model.TerminalWireFrame
import org.junit.Test
import java.io.ByteArrayInputStream

class TerminalFrameCodecTest {

    @Test
    fun encodeData_and_readNextFrame_roundTripsPayload() {
        val raw = "echo hello \u001b_Ga=T,f=100;AAAA\u001b\\".toByteArray()
        val encoded = TerminalFrameCodec.encodeData(raw)

        val frame = TerminalFrameCodec.readNextFrame(ByteArrayInputStream(encoded))
        assertThat(frame).isInstanceOf(TerminalWireFrame.Data::class.java)
        val data = (frame as TerminalWireFrame.Data).bytes
        assertThat(data).isEqualTo(raw)
    }

    @Test
    fun encodeResize_and_encodeSignal_roundTripExactValues() {
        val resizeBytes = TerminalFrameCodec.encodeResize(cols = 120, rows = 42, xpix = 1080, ypix = 1890)
        val sigBytes = TerminalFrameCodec.encodeSignal(2)
        val combined = resizeBytes + sigBytes
        val input = ByteArrayInputStream(combined)

        val f1 = TerminalFrameCodec.readNextFrame(input)
        val f2 = TerminalFrameCodec.readNextFrame(input)
        val eof = TerminalFrameCodec.readNextFrame(input)

        assertThat(f1).isEqualTo(TerminalWireFrame.Resize(120, 42, 1080, 1890))
        assertThat(f2).isEqualTo(TerminalWireFrame.Signal(2))
        assertThat(eof).isNull()
    }
}
