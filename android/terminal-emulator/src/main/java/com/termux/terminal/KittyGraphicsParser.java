package com.termux.terminal;

import java.io.ByteArrayOutputStream;
import java.util.Base64;
import java.util.zip.Inflater;

/**
 * Pure JVM parser and pixel converter for Kitty Terminal Graphics Protocol (`APC G...`).
 */
public final class KittyGraphicsParser {

    public static final class Command {
        public char action = 'T';       // 'q', 't', 'T', 'p', 'd'
        public int format = 32;         // 24 RGB, 32 RGBA, 100 PNG
        public char medium = 'd';       // 'd' direct, 'f' file, 't' temp
        public char compression = 0;    // 0 raw, 'z' zlib
        public int imageId = 0;
        public int srcWidth = 0;        // s
        public int srcHeight = 0;       // v
        public int cols = 0;            // c
        public int rows = 0;            // r
        public int quiet = 0;           // q (0=all, 1=suppress OK, 2=suppress all)
        public boolean more = false;    // m=1
        public boolean moveCursor = true; // C=0 -> true, C=1 -> false
        public char deleteTarget = 'a'; // d
        public String payloadBase64 = "";
    }

    private KittyGraphicsParser() {}

    /** Returns parsed command if APC starts with Kitty `'G'`, or `null` otherwise. */
    public static Command parse(CharSequence apcContent) {
        if (apcContent == null || apcContent.length() == 0 || apcContent.charAt(0) != 'G') {
            return null;
        }
        String raw = apcContent.subSequence(1, apcContent.length()).toString();
        int semi = raw.indexOf(';');
        String header = (semi >= 0) ? raw.substring(0, semi) : raw;
        String payload = (semi >= 0 && semi + 1 < raw.length()) ? raw.substring(semi + 1) : "";

        Command cmd = new Command();
        cmd.payloadBase64 = payload;
        if (!header.isEmpty()) {
            String[] parts = header.split(",");
            for (String part : parts) {
                int eq = part.indexOf('=');
                if (eq <= 0 || eq + 1 >= part.length()) continue;
                String key = part.substring(0, eq).trim();
                String val = part.substring(eq + 1).trim();
                switch (key) {
                    case "a": cmd.action = val.charAt(0); break;
                    case "f": cmd.format = parseIntOr(val, 32); break;
                    case "t": cmd.medium = val.charAt(0); break;
                    case "o": cmd.compression = val.charAt(0); break;
                    case "i": cmd.imageId = parseIntOr(val, 0); break;
                    case "s": cmd.srcWidth = parseIntOr(val, 0); break;
                    case "v": cmd.srcHeight = parseIntOr(val, 0); break;
                    case "c": cmd.cols = parseIntOr(val, 0); break;
                    case "r": cmd.rows = parseIntOr(val, 0); break;
                    case "q": cmd.quiet = parseIntOr(val, 0); break;
                    case "m": cmd.more = val.equals("1"); break;
                    case "C": cmd.moveCursor = !val.equals("1"); break;
                    case "d": cmd.deleteTarget = val.charAt(0); break;
                    default: break;
                }
            }
        }
        return cmd;
    }

    public static byte[] decodeAndInflatePayload(String base64Text, char compression) {
        if (base64Text == null || base64Text.isEmpty()) return new byte[0];
        StringBuilder cleaned = new StringBuilder(base64Text.length());
        for (int i = 0; i < base64Text.length(); i++) {
            char ch = base64Text.charAt(i);
            if (!Character.isWhitespace(ch)) cleaned.append(ch);
        }
        byte[] raw = Base64.getDecoder().decode(cleaned.toString());
        if (compression != 'z') return raw;
        return inflateZlib(raw);
    }

    public static int[] rawPixelsToArgb(byte[] raw, int width, int height, int format) {
        if (width <= 0 || height <= 0 || raw == null) return null;
        int stride = (format == 24) ? 3 : 4;
        long needed = (long) width * (long) height * stride;
        if (raw.length < needed || needed > 64L * 1024L * 1024L) return null;
        int count = width * height;
        int[] argb = new int[count];
        for (int i = 0; i < count; i++) {
            int off = i * stride;
            int r = raw[off] & 0xFF;
            int g = raw[off + 1] & 0xFF;
            int b = raw[off + 2] & 0xFF;
            int a = (stride == 4) ? (raw[off + 3] & 0xFF) : 0xFF;
            argb[i] = (a << 24) | (r << 16) | (g << 8) | b;
        }
        return argb;
    }

    private static byte[] inflateZlib(byte[] input) {
        Inflater inflater = new Inflater();
        try {
            inflater.setInput(input);
            ByteArrayOutputStream out = new ByteArrayOutputStream(Math.min(input.length * 4, 1024 * 1024));
            byte[] buf = new byte[8192];
            while (!inflater.finished()) {
                int count = inflater.inflate(buf);
                if (count == 0) {
                    if (inflater.needsInput()) break;
                }
                out.write(buf, 0, count);
                if (out.size() > 64 * 1024 * 1024) break;
            }
            return out.toByteArray();
        } catch (Exception e) {
            return null;
        } finally {
            inflater.end();
        }
    }

    private static int parseIntOr(String s, int fallback) {
        try { return Integer.parseInt(s); } catch (NumberFormatException e) { return fallback; }
    }
}
