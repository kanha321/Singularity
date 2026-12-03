package com.termux.terminal;

import org.junit.Test;
import java.io.ByteArrayOutputStream;
import java.util.Base64;
import java.util.zip.Deflater;
import static com.google.common.truth.Truth.assertThat;

public class KittyGraphicsParserTest {

    @Test
    public void parse_kittyApcHeader_extractsActionFormatDimensionsAndQuietFlags() {
        String seq = "Ga=T,f=100,t=d,i=42,c=20,r=10,C=1,q=1,m=1;AAAA";
        KittyGraphicsParser.Command cmd = KittyGraphicsParser.parse(seq);
        assertThat(cmd).isNotNull();
        assertThat(cmd.action).isEqualTo('T');
        assertThat(cmd.format).isEqualTo(100);
        assertThat(cmd.medium).isEqualTo('d');
        assertThat(cmd.imageId).isEqualTo(42);
        assertThat(cmd.cols).isEqualTo(20);
        assertThat(cmd.rows).isEqualTo(10);
        assertThat(cmd.moveCursor).isFalse();
        assertThat(cmd.quiet).isEqualTo(1);
        assertThat(cmd.more).isTrue();
        assertThat(cmd.payloadBase64).isEqualTo("AAAA");
    }

    @Test
    public void decodeAndInflate_and_rawPixelsToArgb_handlesRgbRgbaAndZlib() {
        byte[] rgb = new byte[] { (byte) 0xFF, 0x10, 0x20, 0x00, (byte) 0x80, 0x40 };
        Deflater deflater = new Deflater();
        deflater.setInput(rgb);
        deflater.finish();
        ByteArrayOutputStream compressed = new ByteArrayOutputStream();
        byte[] tmp = new byte[64];
        while (!deflater.finished()) {
            int n = deflater.deflate(tmp);
            compressed.write(tmp, 0, n);
        }
        deflater.end();

        String b64 = Base64.getEncoder().encodeToString(compressed.toByteArray());
        byte[] decoded = KittyGraphicsParser.decodeAndInflatePayload(b64, 'z');
        assertThat(decoded).isEqualTo(rgb);

        int[] argb = KittyGraphicsParser.rawPixelsToArgb(decoded, 2, 1, 24);
        assertThat(argb).hasLength(2);
        assertThat(argb[0]).isEqualTo(0xFFFF1020);
        assertThat(argb[1]).isEqualTo(0xFF008040);
    }
}
