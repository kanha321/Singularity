package com.termux.terminal;

/** Transport bridge forwarding VT100 keyboard input and window geometry to a remote PTY host. */
public interface RemotePtyTransport {
    void sendInput(byte[] data, int offset, int count);

    void sendResize(int cols, int rows, int xpix, int ypix);

    void close();
}
