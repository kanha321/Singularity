pub(super) fn start_root_port_script(port: u16) -> String {
    let stop = stop_root_port_script(port);
    let hex = format!("{port:04X}");
    format!(
        "SRC=/data/local/tmp/madbfs-server; BIN=/data/local/tmp/madbfs-root-server; \
         PID_FILE=/data/local/tmp/madbfs-root-{port}.pid; {stop}; PID=''; i=0; \
         while [ $i -lt 30 ]; do \
           if [ -z \"$PID\" ] || ! kill -0 \"$PID\" 2>/dev/null; then \
             if [ -s \"$SRC\" ] && cp -f \"$SRC\" \"$BIN\" 2>/dev/null && chmod 755 \"$BIN\" 2>/dev/null; then \
               nohup \"$BIN\" --port {port} </dev/null >/dev/null 2>&1 & PID=$!; echo \"$PID\" > \"$PID_FILE\"; \
             fi; \
           fi; \
           if [ -n \"$PID\" ] && kill -0 \"$PID\" 2>/dev/null && grep -qiE \":{hex} [0-9A-F:]+ 0A \" /proc/net/tcp /proc/net/tcp6 2>/dev/null; then exit 0; fi; \
           sleep 0.1; i=$((i + 1)); \
         done; echo \"madbfs root server failed on port {port}\" >&2; exit 1"
    )
}

pub(super) fn stop_root_port_script(port: u16) -> String {
    format!(
        "PID_FILE=/data/local/tmp/madbfs-root-{port}.pid; \
         if [ -f \"$PID_FILE\" ]; then kill $(cat \"$PID_FILE\") 2>/dev/null || true; rm -f \"$PID_FILE\"; fi; \
         for p in $(pidof madbfs-root-server 2>/dev/null) $(pidof madbfs-server 2>/dev/null); do \
           if tr '\\0' ' ' < \"/proc/$p/cmdline\" 2>/dev/null | grep -q -- \"--port {port}\"; then kill \"$p\" 2>/dev/null || true; fi; \
         done"
    )
}
