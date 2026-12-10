// Codex Auto Resume - the setup program's progress window during a handover (v0.6.27-beta.4, the maintainer's decision 5
// of 2026-12-10; the beta's live acceptance, finding 2).
//
// v0.6.26's update hands a Rust release to that release's own setup program, codex-auto-resume-setup.exe, which runs the
// archive's install.ps1 and has no window of its own: the person saw only v0.6.26's window, waiting, its log saying the
// setup program's own window installs it. That program now starts this one - the window program the archive carries
// beside it, payload\CodexAutoResumeSettings.exe - with `--setup-progress <update|another|install>`, and hands it the
// installer's lines on its standard input (InstallerHandover). This shows them in the installer window, the setup
// window's own (InstallerWindow): its Progress page, the steps and the bar the lines and counts move, the log; a run that
// ended well closes it, and the setup program opens the new Dashboard; one that did not ends on the Finish page, with
// the installer's code and its log, until it is closed.
//
// It reads the installation's look and language (SettingsRemove's Look and StoredLanguage) and the archive's own words,
// version and edition, and nothing else. It runs nothing, writes nothing and asks nothing.

using System;
using System.Drawing;
using System.IO;
using System.Text;
using System.Windows.Forms;

namespace CodexAutoResume
{
    internal static class SetupHandover
    {
        internal static int Run(string[] argv)
        {
            try
            {
                // This program's own folder: the archive's payload\, whose app\ is the release being installed.
                string app = Path.Combine(AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\'), "app");
                string home = InstallerFlow.HomeFrom(Environment.GetEnvironmentVariable("CODEX_AUTO_RESUME_PLUGIN_HOME"),
                                                     Environment.GetFolderPath(Environment.SpecialFolder.UserProfile));
                Font font = SettingsRemove.Look(home);
                string language = InstallerLanguages.Resolve(SettingsRemove.StoredLanguage(home), InstallerLanguages.Preferred());
                var words = new InstallerWords(SettingsRemove.Catalog(app, language), language);
                string edition = InstallerFlow.EditionOfSource(Path.Combine(app, "src")) ?? InstallerFlow.Standard;
                string version = VersionIn(app);
                string installed = InstallerFlow.InstalledAt(home);
                string from = installed == null ? "" : VersionIn(Path.Combine(home, "app"));
                var flow = InstallerHandover.FlowFor(argv[1], home, edition, installed, version, from);
                var window = new InstallerWindow(flow, words, null,
                    delegate(InstallerFlow answered, Action<string> heard, Action<double> unpacked)
                    {
                        // UTF-8, as the setup program writes it: never the console's code page.
                        int ended;
                        using (var input = new StreamReader(Console.OpenStandardInput(), new UTF8Encoding(false)))
                            ended = InstallerHandover.Relay(input, heard);
                        heard(InstallerHandover.HandoverLine(from, version, ended));
                        return ended;
                    }, null, font);
                SettingsRemove.Present(window);
                Application.Run(window);
                return EndCode(window);
            }
            catch (Exception)
            {
                // Nothing to show it with: the setup program goes on installing, and its log says what happened.
                return InstallerHandover.NoEnd;
            }
        }

        /// The code the setup program is given: the window's own end, or 0 for a window closed before the install
        /// ended (the setup program's log says that end), as the uninstall window's (SettingsRemove).
        private static int EndCode(InstallerWindow ended)
        {
            return ended.Code == int.MinValue ? 0 : ended.Code;
        }

        private static string VersionIn(string app)
        {
            return InstallerFlow.VersionOf(SettingsRemove.Read(Path.Combine(Path.Combine(app, ".codex-plugin"), "plugin.json"))) ?? "";
        }
    }
}
