# Long-Running TCP Smoke Test

Use this manual smoke test to check that a TCP slave remains usable during a 30 minute run.

## Steps

1. Start the desktop app:

   ```powershell
   pnpm tauri dev
   ```

2. Create a TCP slave bound to `127.0.0.1:1502`.
3. Set holding register `0` to `0x1234`.
4. In the Rules workspace, create an interval rule that increments holding register `1` every `1000 ms`.
5. Create a mapping rule: `InputRegister[20] = HoldingRegister[1]`.
6. Export the rule set to JSON, import it into another stopped TCP slave, and confirm both rules appear.
7. From a Modbus TCP client, read holding registers `0..1` and input register `20` at least once per second for 30 minutes or longer.
8. During and after the run, confirm:
   - holding register `0` stays stable and returns `0x1234`;
   - holding register `1` changes over time;
   - input register `20` follows holding register `1`;
   - the traffic log continues updating and does not freeze;
   - process memory does not grow continuously;
   - exported rules JSON can be imported without validation errors;
   - after saving and reopening the `.mbsim` project, the TCP configuration, holding register values, and rules are retained.

## Fault Simulation Spot Check

1. Add a forced-exception rule for function `0x03`, holding register address `0`, exception code `2`.
2. Send a matching read request and confirm the client receives the configured Modbus exception.
3. Disable the rule and confirm normal reads resume.
4. Add a delay rule and confirm the traffic row elapsed time includes the delay.
