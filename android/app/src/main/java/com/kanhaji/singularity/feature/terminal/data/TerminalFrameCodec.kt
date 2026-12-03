package com.kanhaji.singularity.feature.terminal.data

import com.kanhaji.singularity.feature.terminal.model.TerminalWireFrame
import java.io.EOFException
import java.io.InputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder

object TerminalFrameCodec {
    const val OP_DATA: Byte = 0x01
    const val OP_RESIZE: Byte = 0x02
    const val OP_SIGNAL: Byte = 0x03
    const val OP_EXIT: Byte = 0x04
    private const val MAX_FRAME_LEN = 16 * 1024 * 1024

    fun encodeData(data: ByteArray, offset: Int = 0, count: Int = data.size): ByteArray {
        val safeCount = count.coerceAtLeast(0)
        val out = ByteArray(5 + safeCount)
        out[0] = OP_DATA
        writeIntBe(out, 1, safeCount)
        if (safeCount > 0) System.arraycopy(data, offset, out, 5, safeCount)
        return out
    }

    fun encodeResize(cols: Int, rows: Int, xpix: Int, ypix: Int): ByteArray =
        ByteBuffer.allocate(13).order(ByteOrder.BIG_ENDIAN)
            .put(OP_RESIZE)
            .putInt(8)
            .putShort(cols.coerceIn(1, 65535).toShort())
            .putShort(rows.coerceIn(1, 65535).toShort())
            .putShort(xpix.coerceIn(0, 65535).toShort())
            .putShort(ypix.coerceIn(0, 65535).toShort())
            .array()

    fun encodeSignal(sig: Int): ByteArray =
        ByteBuffer.allocate(9).order(ByteOrder.BIG_ENDIAN)
            .put(OP_SIGNAL)
            .putInt(4)
            .putInt(sig)
            .array()

    fun readNextFrame(input: InputStream): TerminalWireFrame? {
        val header = ByteArray(5)
        if (!readFullyOrEof(input, header)) return null
        val op = header[0]
        val len = ByteBuffer.wrap(header, 1, 4).order(ByteOrder.BIG_ENDIAN).int
        require(len in 0..MAX_FRAME_LEN) { "Invalid terminal frame size: $len" }
        val payload = ByteArray(len)
        if (len > 0) readExact(input, payload)

        return when (op) {
            OP_DATA -> TerminalWireFrame.Data(payload)
            OP_RESIZE -> {
                val bb = ByteBuffer.wrap(payload).order(ByteOrder.BIG_ENDIAN)
                TerminalWireFrame.Resize(
                    cols = bb.short.toInt() and 0xFFFF,
                    rows = bb.short.toInt() and 0xFFFF,
                    xpix = bb.short.toInt() and 0xFFFF,
                    ypix = bb.short.toInt() and 0xFFFF
                )
            }
            OP_SIGNAL -> TerminalWireFrame.Signal(ByteBuffer.wrap(payload).order(ByteOrder.BIG_ENDIAN).int)
            OP_EXIT -> TerminalWireFrame.Exit(ByteBuffer.wrap(payload).order(ByteOrder.BIG_ENDIAN).int)
            else -> throw IllegalStateException("Unknown terminal frame opcode: $op")
        }
    }

    private fun writeIntBe(dst: ByteArray, offset: Int, value: Int) {
        dst[offset] = (value ushr 24).toByte()
        dst[offset + 1] = (value ushr 16).toByte()
        dst[offset + 2] = (value ushr 8).toByte()
        dst[offset + 3] = value.toByte()
    }

    private fun readFullyOrEof(input: InputStream, buf: ByteArray): Boolean {
        var readTotal = 0
        while (readTotal < buf.size) {
            val n = input.read(buf, readTotal, buf.size - readTotal)
            if (n < 0) {
                if (readTotal == 0) return false
                throw EOFException("Truncated terminal frame header")
            }
            readTotal += n
        }
        return true
    }

    private fun readExact(input: InputStream, buf: ByteArray) {
        var readTotal = 0
        while (readTotal < buf.size) {
            val n = input.read(buf, readTotal, buf.size - readTotal)
            if (n < 0) throw EOFException("Truncated terminal frame payload")
            readTotal += n
        }
    }
}
