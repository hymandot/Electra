# Quick start

1. Extract the archive and open its directory.
2. Launch `electra-gui` on Linux or `electra-gui.exe` on Windows. The desktop opens with a 5 V divider.
3. Select **Run**. The Results pane shows 2.5 V at `v(out)`.
4. Replace the analysis command with `verify v(out) 2.37 2.63` and run it. The ideal divider passes the constraint with a certified interval.
5. Open `examples/rc-step.cir`. Enter `tran 10u 5m --trace v(out)` and run it to plot a charging capacitor.
6. Save a project as `rc.electra` to keep the inputs with the command. Export `rc.html` to share a report that opens offline.

From a terminal, `electra dc examples/divider.cir --trace 'v(out)'` prints CSV. Use `./electra` on Linux or `.\electra.exe` on Windows when the extracted directory is outside your executable search path.

See the [user guide](USER_GUIDE.md) for command details and exit codes.
