# Long-Running TCP Smoke Test

Use this manual smoke test to check that a TCP slave remains usable during a 30 minute run.

## Steps

1. Start the desktop app:

   ```powershell
   pnpm tauri dev
   ```

2. Create a TCP slave bound to `127.0.0.1:1502`.
3. Set holding register `0` to `0x1234`.
4. From a Modbus TCP client, read holding register `0` at least once per second for 30 minutes or longer.
5. During and after the run, confirm:
   - responses stay stable and return `0x1234`;
   - the traffic log continues updating and does not freeze;
   - process memory does not grow continuously;
   - after saving and reopening the `.mbsim` project, the TCP configuration and holding register value are retained.
