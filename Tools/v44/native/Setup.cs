// Offline per-user package. Keep saves and unrelated files outside the installation lifecycle.
using System;
using System.IO;
using System.Reflection;
using System.Security.Cryptography;
using System.Windows.Forms;

internal static class Setup {
    const string Game = "fes-v44-shell.exe";
    const string Title = "세상을 살 수 있는데 굳이 구해야 할까?";
    static string Digest(Stream stream) {
        using (var sha = SHA256.Create())
            return BitConverter.ToString(sha.ComputeHash(stream)).Replace("-", "");
    }
    static string HashFile(string path) {
        using (var input = File.OpenRead(path)) return Digest(input);
    }
    static void Install(string folder, string hash) {
        Directory.CreateDirectory(folder);
        string target = Path.Combine(folder, Game);
        if (File.Exists(target)) {
            if (HashFile(target) != hash) throw new IOException("기존 실행 파일이 다릅니다. 다른 폴더를 선택하세요.");
            return;
        }
        string temp = Path.Combine(folder, Path.GetRandomFileName());
        using (var input = Assembly.GetExecutingAssembly().GetManifestResourceStream(Game)) {
            try {
                using (var output = new FileStream(temp, FileMode.CreateNew, FileAccess.Write)) {
                    input.CopyTo(output);
                    output.Flush(true);
                }
                if (HashFile(temp) != hash) throw new IOException("설치 파일을 확인할 수 없습니다.");
                File.Move(temp, target);
            } finally { if (File.Exists(temp)) File.Delete(temp); }
        }
    }
    static void Remove(string folder, string hash) {
        string path = Path.Combine(folder, Game);
        if (HashFile(path) != hash) throw new IOException("파일이 변경되어 삭제하지 않았습니다.");
        File.Delete(path);
    }
    [STAThread]
    static int Main(string[] args) {
        bool verify = args.Length == 1 && args[0] == "/verify";
        try {
            string hash;
            using (var input = Assembly.GetExecutingAssembly().GetManifestResourceStream(Game))
                hash = Digest(input);
            if (verify) {
                string temp = Path.Combine(Path.GetTempPath(), "V44-" + Guid.NewGuid().ToString("N"));
                string current = Path.Combine(temp, hash.Substring(0, 12));
                string previous = Path.Combine(temp, "previous");
                Directory.CreateDirectory(previous);
                string old = Path.Combine(previous, Game);
                string save = Path.Combine(temp, "free-p4-v1.slot");
                File.WriteAllText(old, "previous build");
                File.WriteAllText(save, "preserved save");
                Install(current, hash);
                Install(current, hash);
                Remove(current, hash);
                if (File.ReadAllText(save) != "preserved save" || File.ReadAllText(old) != "previous build")
                    throw new IOException("Upgrade affected a previous file");
                File.Delete(old);
                File.Delete(save);
                Directory.Delete(previous, false);
                Directory.Delete(current, false);
                Directory.Delete(temp, false);
                return 0;
            }
            Application.EnableVisualStyles();
            string folder = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs", "FES-V44-Plan4", hash.Substring(0, 12));
            string target = Path.Combine(folder, Game);
            bool exists = File.Exists(target);
            string question = exists ? "이 버전의 실행 파일을 제거할까요? 저장 기록은 유지됩니다." :
                "이 버전을 설치할까요? 실행하려면 Microsoft Edge WebView2가 필요합니다.";
            if (MessageBox.Show(question + Environment.NewLine + target, Title, MessageBoxButtons.OKCancel, MessageBoxIcon.Question) != DialogResult.OK) return 0;
            if (exists) {
                Remove(folder, hash);
                MessageBox.Show("실행 파일을 제거했습니다.", Title);
            } else {
                Install(folder, hash);
                MessageBox.Show("설치했습니다. 열린 폴더에서 실행 파일을 선택하세요. 이 설치 프로그램을 다시 열면 제거할 수 있습니다.", Title);
                System.Diagnostics.Process.Start("explorer.exe", "\"" + folder + "\"");
            }
            return 0;
        } catch (Exception error) {
            if (!verify) MessageBox.Show(error.Message, Title, MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 1;
        }
    }
}
