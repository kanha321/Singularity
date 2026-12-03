package com.termux.terminal;

import android.annotation.SuppressLint;
import android.os.Handler;
import android.os.Looper;
import android.os.Message;

import java.nio.charset.StandardCharsets;
import java.util.UUID;

/**
 * Terminal session coupled to an asynchronous remote Linux PTY stream instead of a local JNI fork.
 */
public final class TerminalSession extends TerminalOutput {

    private static final int MSG_NEW_INPUT = 1;
    private static final int MSG_PROCESS_EXITED = 4;

    public final String mHandle = UUID.randomUUID().toString();
    public String mSessionName;

    TerminalEmulator mEmulator;
    TerminalSessionClient mClient;
    private final RemotePtyTransport mTransport;
    private final Integer mTranscriptRows;
    private final ByteQueue mProcessToTerminalIOQueue = new ByteQueue(512 * 1024);
    private final byte[] mUtf8InputBuffer = new byte[5];

    private volatile boolean mRunning = true;
    private int mShellExitStatus = 0;

    final Handler mMainThreadHandler = new MainThreadHandler(Looper.getMainLooper());

    public TerminalSession(
        String sessionName,
        Integer transcriptRows,
        TerminalSessionClient client,
        RemotePtyTransport transport
    ) {
        this.mSessionName = sessionName;
        this.mTranscriptRows = transcriptRows;
        this.mClient = client;
        this.mTransport = transport;
    }

    public void updateTerminalSessionClient(TerminalSessionClient client) {
        mClient = client;
        if (mEmulator != null) {
            mEmulator.updateTerminalSessionClient(client);
        }
    }

    public void updateSize(int columns, int rows, int cellWidthPixels, int cellHeightPixels) {
        int xpix = columns * cellWidthPixels;
        int ypix = rows * cellHeightPixels;
        if (mEmulator == null) {
            mEmulator = new TerminalEmulator(this, columns, rows, cellWidthPixels, cellHeightPixels, mTranscriptRows, mClient);
            mTransport.sendResize(columns, rows, xpix, ypix);
            mMainThreadHandler.sendEmptyMessage(MSG_NEW_INPUT);
        } else {
            mTransport.sendResize(columns, rows, xpix, ypix);
            mEmulator.resize(columns, rows, cellWidthPixels, cellHeightPixels);
        }
    }

    /** Called by background socket/stream reader whenever remote PTY stdout arrives. */
    public void enqueueRemoteOutput(byte[] data, int offset, int length) {
        if (length <= 0) return;
        if (mProcessToTerminalIOQueue.write(data, offset, length)) {
            mMainThreadHandler.sendEmptyMessage(MSG_NEW_INPUT);
        }
    }

    /** Called when remote PTY process exits or stream receives EOF/EXIT. */
    public void notifyRemoteExited(int exitCode) {
        mMainThreadHandler.sendMessage(mMainThreadHandler.obtainMessage(MSG_PROCESS_EXITED, exitCode));
    }

    public String getTitle() {
        return (mEmulator == null) ? mSessionName : mEmulator.getTitle();
    }

    @Override
    public void write(byte[] data, int offset, int count) {
        if (mRunning && count > 0) {
            mTransport.sendInput(data, offset, count);
        }
    }

    public void writeCodePoint(boolean prependEscape, int codePoint) {
        if (codePoint > 1114111 || (codePoint >= 0xD800 && codePoint <= 0xDFFF)) {
            throw new IllegalArgumentException("Invalid code point: " + codePoint);
        }

        int bufferPosition = 0;
        if (prependEscape) mUtf8InputBuffer[bufferPosition++] = 27;

        if (codePoint <= 0b1111111) {
            mUtf8InputBuffer[bufferPosition++] = (byte) codePoint;
        } else if (codePoint <= 0b11111111111) {
            mUtf8InputBuffer[bufferPosition++] = (byte) (0b11000000 | (codePoint >> 6));
            mUtf8InputBuffer[bufferPosition++] = (byte) (0b10000000 | (codePoint & 0b111111));
        } else if (codePoint <= 0b1111111111111111) {
            mUtf8InputBuffer[bufferPosition++] = (byte) (0b11100000 | (codePoint >> 12));
            mUtf8InputBuffer[bufferPosition++] = (byte) (0b10000000 | ((codePoint >> 6) & 0b111111));
            mUtf8InputBuffer[bufferPosition++] = (byte) (0b10000000 | (codePoint & 0b111111));
        } else {
            mUtf8InputBuffer[bufferPosition++] = (byte) (0b11110000 | (codePoint >> 18));
            mUtf8InputBuffer[bufferPosition++] = (byte) (0b10000000 | ((codePoint >> 12) & 0b111111));
            mUtf8InputBuffer[bufferPosition++] = (byte) (0b10000000 | ((codePoint >> 6) & 0b111111));
            mUtf8InputBuffer[bufferPosition++] = (byte) (0b10000000 | (codePoint & 0b111111));
        }
        write(mUtf8InputBuffer, 0, bufferPosition);
    }

    public TerminalEmulator getEmulator() {
        return mEmulator;
    }

    protected void notifyScreenUpdate() {
        if (mClient != null) mClient.onTextChanged(this);
    }

    public void reset() {
        if (mEmulator != null) {
            mEmulator.reset();
            notifyScreenUpdate();
        }
    }

    public void finishIfRunning() {
        if (mRunning) {
            mRunning = false;
            mTransport.close();
        }
    }

    public synchronized boolean isRunning() {
        return mRunning;
    }

    public synchronized int getExitStatus() {
        return mShellExitStatus;
    }

    public int getPid() {
        return mRunning ? 1 : -1;
    }

    @Override
    public void titleChanged(String oldTitle, String newTitle) {
        if (mClient != null) mClient.onTitleChanged(this);
    }

    @Override
    public void onCopyTextToClipboard(String text) {
        if (mClient != null) mClient.onCopyTextToClipboard(this, text);
    }

    @Override
    public void onPasteTextFromClipboard() {
        if (mClient != null) mClient.onPasteTextFromClipboard(this);
    }

    @Override
    public void onBell() {
        if (mClient != null) mClient.onBell(this);
    }

    @Override
    public void onColorsChanged() {
        if (mClient != null) mClient.onColorsChanged(this);
    }

    @SuppressLint("HandlerLeak")
    class MainThreadHandler extends Handler {
        final byte[] mReceiveBuffer = new byte[64 * 1024];

        MainThreadHandler(Looper looper) {
            super(looper);
        }

        @Override
        public void handleMessage(Message msg) {
            if (mEmulator == null) return;
            int bytesRead;
            while ((bytesRead = mProcessToTerminalIOQueue.read(mReceiveBuffer, false)) > 0) {
                mEmulator.append(mReceiveBuffer, bytesRead);
            }
            notifyScreenUpdate();

            if (msg.what == MSG_PROCESS_EXITED) {
                int exitCode = (Integer) msg.obj;
                mRunning = false;
                mShellExitStatus = exitCode;
                String exitMsg = "\r\n[PC shell exited (code " + exitCode + ")]";
                byte[] bytes = exitMsg.getBytes(StandardCharsets.UTF_8);
                mEmulator.append(bytes, bytes.length);
                notifyScreenUpdate();
                if (mClient != null) mClient.onSessionFinished(TerminalSession.this);
            }
        }
    }
}
