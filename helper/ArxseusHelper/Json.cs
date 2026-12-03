using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;

namespace ArxseusHelper
{
    /// <summary>
    /// Penulis JSON kecil tanpa dependensi (System.Text.Json tidak ada di .NET
    /// Framework). Angka memakai InvariantCulture; NaN/Infinity menjadi null.
    /// </summary>
    internal sealed class Json
    {
        private readonly StringBuilder sb = new StringBuilder(2048);
        // Satu entri per objek/array yang terbuka: sudah ada isinya (perlu koma)?
        private readonly Stack<bool> hasItems = new Stack<bool>();
        private bool afterKey;

        public override string ToString() { return sb.ToString(); }

        private void BeforeValue()
        {
            if (afterKey) { afterKey = false; return; }
            if (hasItems.Count > 0)
            {
                if (hasItems.Pop()) sb.Append(',');
                hasItems.Push(true);
            }
        }

        public Json BeginObject() { BeforeValue(); sb.Append('{'); hasItems.Push(false); return this; }
        public Json EndObject() { sb.Append('}'); hasItems.Pop(); return this; }
        public Json BeginArray() { BeforeValue(); sb.Append('['); hasItems.Push(false); return this; }
        public Json EndArray() { sb.Append(']'); hasItems.Pop(); return this; }

        public Json Key(string name)
        {
            BeforeValue();
            sb.Append(Quote(name)).Append(':');
            afterKey = true;
            return this;
        }

        public Json Value(string value) { BeforeValue(); sb.Append(value == null ? "null" : Quote(value)); return this; }
        public Json Value(double? value) { BeforeValue(); sb.Append(Number(value)); return this; }
        public Json Value(bool value) { BeforeValue(); sb.Append(value ? "true" : "false"); return this; }

        public Json Prop(string name, string value) { return Key(name).Value(value); }
        public Json Prop(string name, double? value) { return Key(name).Value(value); }
        public Json Prop(string name, bool value) { return Key(name).Value(value); }

        public static string Number(double? value)
        {
            if (!value.HasValue || double.IsNaN(value.Value) || double.IsInfinity(value.Value)) return "null";
            return value.Value.ToString("0.###", CultureInfo.InvariantCulture);
        }

        public static string Quote(string text)
        {
            var b = new StringBuilder(text.Length + 2);
            b.Append('"');
            foreach (char c in text)
            {
                switch (c)
                {
                    case '"': b.Append("\\\""); break;
                    case '\\': b.Append("\\\\"); break;
                    case '\n': b.Append("\\n"); break;
                    case '\r': b.Append("\\r"); break;
                    case '\t': b.Append("\\t"); break;
                    default:
                        if (c < 0x20) b.Append("\\u").Append(((int)c).ToString("x4"));
                        else b.Append(c);
                        break;
                }
            }
            b.Append('"');
            return b.ToString();
        }

        /// <summary>Tulis atomik (berkas sementara lalu ganti) agar pembaca tidak melihat setengah berkas.</summary>
        public static void WriteAtomic(string path, string content)
        {
            string tmp = path + ".tmp";
            File.WriteAllText(tmp, content, new UTF8Encoding(false));
            if (File.Exists(path)) File.Replace(tmp, path, null);
            else File.Move(tmp, path);
        }
    }
}
