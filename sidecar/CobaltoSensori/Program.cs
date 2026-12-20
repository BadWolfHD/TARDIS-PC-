// Cobalto – sensori avanzati (componente opzionale, richiede amministratore).
//
// Protocollo: una riga JSON al secondo sulla named pipe \\.\pipe\cobalto-sensori:
//   {"pawnio":true|false,"sensors":[{"hardware":"...","hw_type":"cpu|gpu|storage|memory|mainboard|other","name":"...","type":"Temperature","value":42.0,"identifier":"/intelcpu/0/temperature/0"}]}
// - "pawnio": se il driver PawnIO (installato a parte dall'utente) è presente. Senza, la libreria non legge
//   temperatura, potenza e frequenza della CPU né i sensori della scheda madre. Cobalto non lo installa mai.
// - La pipe è in SOLA LETTURA per gli utenti interattivi (nessuno può scrivere o impartire comandi).
// - Nessuna connessione di rete, nessun file scritto, nessuna telemetria.
// - Termina da solo quando il processo dell'app (--parent-pid) si chiude.
using System;
using System.Diagnostics;
using System.IO;
using System.IO.Pipes;
using System.Security.AccessControl;
using System.Security.Principal;
using System.Text;
using System.Threading;
using LibreHardwareMonitor.Hardware;
using Microsoft.Win32;

namespace CobaltoSensori
{
    internal static class Program
    {
        private const string PipeName = "cobalto-sensori";
        private static Computer _computer;
        private static int _closing;
        private static bool _pawnio;

        // Scarica il driver di LibreHardwareMonitor e libera i suoi file: va fatto prima di uscire, altrimenti il file del
        // driver resta in uso fino al riavvio e la cartella di Cobalto non si può cancellare.
        private static void CloseHardware()
        {
            if (Interlocked.Exchange(ref _closing, 1) != 0) return;
            try { _computer?.Close(); } catch { }
        }

        // Il driver PawnIO lo installa l'utente (non è incluso in Cobalto né nella libreria). Si cerca il suo servizio
        // o il suo file: è solo un'informazione per l'interfaccia, non cambia come si leggono i sensori.
        private static bool PawnIoPresent()
        {
            try
            {
                using (var k = Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Services\PawnIO"))
                    if (k != null) return true;
            }
            catch { }
            try { return File.Exists(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "PawnIO", "PawnIO.sys")); }
            catch { return false; }
        }

        private static int Main(string[] args)
        {
            int parentPid = 0;
            for (int i = 0; i < args.Length - 1; i++)
                if (args[i] == "--parent-pid") int.TryParse(args[i + 1], out parentPid);

            if (parentPid > 0) WatchParent(parentPid);

            var computer = new Computer
            {
                IsCpuEnabled = true,
                IsGpuEnabled = true,
                IsMemoryEnabled = true,
                IsMotherboardEnabled = true,
                IsStorageEnabled = true,
                IsControllerEnabled = false,
                IsNetworkEnabled = false,
                IsPsuEnabled = false,
                IsBatteryEnabled = false,
            };
            _computer = computer;
            _pawnio = PawnIoPresent();
            AppDomain.CurrentDomain.ProcessExit += (s, e) => CloseHardware();
            try { computer.Open(); }
            catch { CloseHardware(); return 2; }

            var security = new PipeSecurity();
            var me = WindowsIdentity.GetCurrent().User;
            security.AddAccessRule(new PipeAccessRule(me, PipeAccessRights.FullControl, AccessControlType.Allow));
            security.AddAccessRule(new PipeAccessRule(new SecurityIdentifier(WellKnownSidType.BuiltinAdministratorsSid, null), PipeAccessRights.FullControl, AccessControlType.Allow));
            // Utenti con sessione interattiva: solo lettura.
            security.AddAccessRule(new PipeAccessRule(new SecurityIdentifier(WellKnownSidType.InteractiveSid, null), PipeAccessRights.Read | PipeAccessRights.Synchronize, AccessControlType.Allow));

            while (true)
            {
                try
                {
                    using (var pipe = new NamedPipeServerStream(PipeName, PipeDirection.Out, 1, PipeTransmissionMode.Byte, PipeOptions.None, 0, 4096, security))
                    {
                        pipe.WaitForConnection();
                        using (var w = new StreamWriter(pipe, new UTF8Encoding(false)) { AutoFlush = true, NewLine = "\n" })
                        {
                            while (pipe.IsConnected)
                            {
                                w.WriteLine(Snapshot(computer));
                                Thread.Sleep(1000);
                            }
                        }
                    }
                }
                catch (IOException) { /* il client si è disconnesso: si attende il prossimo */ }
                catch (Exception) { Thread.Sleep(2000); }
            }
        }

        private static void WatchParent(int pid)
        {
            var t = new Thread(() =>
            {
                try { Process.GetProcessById(pid).WaitForExit(); } catch { }
                CloseHardware();
                Environment.Exit(0);
            }) { IsBackground = true };
            t.Start();
        }

        private static string Snapshot(Computer c)
        {
            var sb = new StringBuilder(_pawnio ? "{\"pawnio\":true,\"sensors\":[" : "{\"pawnio\":false,\"sensors\":[");
            bool first = true;
            foreach (var hw in c.Hardware) Collect(hw, sb, ref first);
            return sb.Append("]}").ToString();
        }

        private static void Collect(IHardware hw, StringBuilder sb, ref bool first)
        {
            hw.Update();
            foreach (var s in hw.Sensors)
            {
                if (!s.Value.HasValue) continue;
                float v = s.Value.Value;
                if (float.IsNaN(v) || float.IsInfinity(v)) continue;
                if (!first) sb.Append(',');
                first = false;
                sb.Append("{\"hardware\":").Append(Q(hw.Name))
                  .Append(",\"hw_type\":").Append(Q(Kind(hw.HardwareType)))
                  .Append(",\"name\":").Append(Q(s.Name))
                  .Append(",\"type\":").Append(Q(s.SensorType.ToString()))
                  .Append(",\"value\":").Append(v.ToString("R", System.Globalization.CultureInfo.InvariantCulture))
                  .Append(",\"identifier\":").Append(Q(s.Identifier.ToString())).Append('}');
            }
            foreach (var sub in hw.SubHardware) Collect(sub, sb, ref first);
        }

        private static string Kind(HardwareType t)
        {
            switch (t)
            {
                case HardwareType.Cpu: return "cpu";
                case HardwareType.GpuNvidia:
                case HardwareType.GpuAmd:
                case HardwareType.GpuIntel: return "gpu";
                case HardwareType.Storage: return "storage";
                case HardwareType.Memory: return "memory";
                case HardwareType.Motherboard:
                case HardwareType.SuperIO:
                case HardwareType.EmbeddedController: return "mainboard";
                default: return "other";
            }
        }

        private static string Q(string s)
        {
            var sb = new StringBuilder("\"");
            foreach (char ch in s ?? "")
            {
                if (ch == '"' || ch == '\\') sb.Append('\\').Append(ch);
                else if (ch < 0x20) sb.AppendFormat("\\u{0:x4}", (int)ch);
                else sb.Append(ch);
            }
            return sb.Append('"').ToString();
        }
    }
}
