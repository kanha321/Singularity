package com.termux.terminal;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;

import java.util.LinkedHashMap;
import java.util.Locale;
import java.util.Map;

/**
 * Handles Kitty Graphics Protocol APC commands inside {@link TerminalEmulator} cleanly.
 */
final class KittyGraphicsHandler {

    private static final int MAX_CACHED_IMAGES = 24;

    private final Map<Integer, Bitmap> mImageCache = new LinkedHashMap<Integer, Bitmap>(MAX_CACHED_IMAGES, 0.75f, true) {
        @Override
        protected boolean removeEldestEntry(Map.Entry<Integer, Bitmap> eldest) {
            return size() > MAX_CACHED_IMAGES;
        }
    };

    private KittyGraphicsParser.Command mPendingCmd;
    private final StringBuilder mChunkBuilder = new StringBuilder();

    public void reset() {
        mPendingCmd = null;
        mChunkBuilder.setLength(0);
    }

    public void handle(TerminalEmulator emu, TerminalOutput session, CharSequence apcContent) {
        KittyGraphicsParser.Command cmd = KittyGraphicsParser.parse(apcContent);
        if (cmd == null) return;

        if (cmd.action == 'q') {
            if (cmd.quiet == 0) {
                sendOkResponse(session, cmd.imageId);
            }
            return;
        }

        if (cmd.action == 'd') {
            handleDelete(emu, cmd);
            return;
        }

        if (cmd.action == 'p') {
            Bitmap cached = mImageCache.get(cmd.imageId);
            if (cached != null) {
                placeBitmap(emu, cached, cmd);
                if (cmd.quiet == 0 && cmd.imageId > 0) sendOkResponse(session, cmd.imageId);
            } else if (cmd.quiet < 2 && cmd.imageId > 0) {
                sendErrorResponse(session, cmd.imageId, "ENOENT:image not found");
            }
            return;
        }

        if (mPendingCmd == null) {
            mPendingCmd = cmd;
            mChunkBuilder.setLength(0);
        } else if (cmd.more) {
            mPendingCmd.more = true;
        }
        mChunkBuilder.append(cmd.payloadBase64);

        if (cmd.more) {
            return;
        }

        KittyGraphicsParser.Command active = mPendingCmd;
        String fullB64 = mChunkBuilder.toString();
        mPendingCmd = null;
        mChunkBuilder.setLength(0);
        mChunkBuilder.trimToSize();

        if (active.medium != 'd') {
            if (active.quiet < 2 && active.imageId > 0) {
                sendErrorResponse(session, active.imageId, "ENOTSUP:medium " + active.medium);
            }
            return;
        }

        byte[] payloadBytes;
        try {
            payloadBytes = KittyGraphicsParser.decodeAndInflatePayload(fullB64, active.compression);
        } catch (Throwable t) {
            if (active.quiet < 2 && active.imageId > 0) sendErrorResponse(session, active.imageId, "EINVAL:bad base64");
            return;
        }
        if (payloadBytes == null || payloadBytes.length == 0) {
            if (active.quiet < 2 && active.imageId > 0) sendErrorResponse(session, active.imageId, "EINVAL:empty image");
            return;
        }

        Bitmap bmp = decodeBitmap(payloadBytes, active);
        if (bmp == null) {
            if (active.quiet < 2 && active.imageId > 0) sendErrorResponse(session, active.imageId, "EINVAL:decode failed");
            return;
        }

        if (active.imageId > 0) {
            mImageCache.put(active.imageId, bmp);
        }
        if (active.action == 'T') {
            placeBitmap(emu, bmp, active);
        }
        if (active.quiet == 0 && active.imageId > 0) {
            sendOkResponse(session, active.imageId);
        }
    }

    private void handleDelete(TerminalEmulator emu, KittyGraphicsParser.Command cmd) {
        char d = Character.toLowerCase(cmd.deleteTarget);
        if (d == 'a' || d == 0) {
            emu.getScreen().clearTerminalBitmaps();
            if (cmd.deleteTarget == 'A') {
                mImageCache.clear();
            }
        } else if (d == 'i' && cmd.imageId > 0) {
            mImageCache.remove(cmd.imageId);
        }
    }

    private Bitmap decodeBitmap(byte[] bytes, KittyGraphicsParser.Command cmd) {
        try {
            if (cmd.format == 100) {
                return BitmapFactory.decodeByteArray(bytes, 0, bytes.length);
            }
            if (cmd.format == 24 || cmd.format == 32) {
                int[] argb = KittyGraphicsParser.rawPixelsToArgb(bytes, cmd.srcWidth, cmd.srcHeight, cmd.format);
                if (argb == null) return null;
                return Bitmap.createBitmap(argb, cmd.srcWidth, cmd.srcHeight, Bitmap.Config.ARGB_8888);
            }
        } catch (Throwable t) {
            if (t instanceof OutOfMemoryError) System.gc();
        }
        return null;
    }

    private void placeBitmap(TerminalEmulator emu, Bitmap bmp, KittyGraphicsParser.Command cmd) {
        int savedRow = emu.getCursorRow();
        int savedCol = emu.getCursorCol();
        int cellW = Math.max(1, emu.getCellWidthPixelsFromHost());
        int cellH = Math.max(1, emu.getCellHeightPixelsFromHost());
        int targetW = (cmd.cols > 0) ? cmd.cols * cellW : bmp.getWidth();
        int targetH = (cmd.rows > 0) ? cmd.rows * cellH : bmp.getHeight();
        boolean preserveAspect = !(cmd.cols > 0 && cmd.rows > 0);

        int[] cursorDelta = emu.getScreen().addTerminalBitmapForBitmap(
            bmp, savedCol, savedRow, cellW, cellH, targetW, targetH, preserveAspect
        );
        if (!cmd.moveCursor) {
            emu.setCursorRowColFromHost(savedRow, savedCol);
            return;
        }
        int col = cursorDelta[1] + savedCol;
        int rowsUsed = cursorDelta[0];
        if (col < emu.mColumns - 1) {
            rowsUsed -= 1;
        } else {
            col = 0;
        }
        for (; rowsUsed > 0; rowsUsed--) {
            emu.doLinefeedFromHost();
        }
        emu.setCursorColFromHost(col);
    }

    private static void sendOkResponse(TerminalOutput out, int id) {
        if (out == null || id <= 0) return;
        out.write(String.format(Locale.US, "\033_Gi=%d;OK\033\\", id));
    }

    private static void sendErrorResponse(TerminalOutput out, int id, String msg) {
        if (out == null || id <= 0) return;
        out.write(String.format(Locale.US, "\033_Gi=%d;%s\033\\", id, msg));
    }
}
