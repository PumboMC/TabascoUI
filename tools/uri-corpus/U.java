// Links with the verdict of the 26.3 client for `open_url`: `new URI(link)` and an
// http or https scheme (`ExtraCodecs.UNTRUSTED_URI`, `Util.parseAndValidateUntrustedUri`).
// The output is crates/pumbo-tabasco-core/tests/data/uri-corpus.txt; CI does not run this:
//
//   java tools/uri-corpus/U.java > crates/pumbo-tabasco-core/tests/data/uri-corpus.txt
//
// One link per line: the verdict, a tab, the link with every character outside
// printable ASCII (and the space and the backslash) written as a backslash, `u` and
// four hex digits.
import java.net.URI;
import java.util.LinkedHashSet;
import java.util.Locale;
import java.util.Set;

public class U {
    public static void main(String[] args) {
        Set<String> links = new LinkedHashSet<>();
        String[] fixed = {
            "https://example.com", "http://example.com", "HTTPS://Example.com", "https://example.com/",
            "https://example.com/a b", "https://example.com/a|b", "https://example.com/a^b", "https://example.com/{x}",
            "https://example.com/<x>", "https://example.com/\"q\"", "https://example.com/a\\b", "https://example.com/`x`",
            "https://example.com/%zz", "https://example.com/%4", "https://example.com/100%", "https://example.com/%41%4a",
            "https://example.com/a#b#c", "https://example.com/##", "https://example.com/#a#", "https://[::1",
            "https://[::1]:80/", "https://ex_ample.com", "https://", "http://", "https:", "https:/x", "https:x",
            "https:///x", "https://:80/", "https://@example.com", "https://user@example.com/", "https://user:pa ss@example.com",
            "https://example.com:port/", "https://example.com:99999999999/", "https://example.com:/", "https://example.com:80:80/",
            "https://example.com:8080/a?b=c#d", "discord.gg/server", "www.example.com", "//example.com", "ftp://example.com",
            "file:///etc/passwd", "javascript:alert(1)", "https://example.com/zażółć", "https://zażółć.pl",
            "https://example.com/ x", "https://example.com/ x", "https://example.com/\u0001", "https://example.com/\u007f",
            "https://example.com/[x]", "https://example.com/?q=[x]", "https://example.com/?a=1&b=%20",
            " https://example.com", "https://example.com ", "https://example.com/😀", "https://example.com/a'b",
            "https://example.com/~a!b$c&d(e)*f+g,h;i=j:k@l", "https://.", "https://-", "https://a..b", "https://1.2.3.4/",
            "https://example.com?q", "https://example.com#f", "https://example.com/?", "https://example.com/#",
            "https://a.b/" + "x".repeat(300), "https://example.com/%", "https://example.com/%%41",
        };
        for (String link : fixed) {
            links.add(link);
        }
        for (char c = 0x20; c < 0x7f; c++) {
            links.add("https://example.com/a" + c + "b");
            links.add("https://example.com/?q=" + c);
            links.add("https://example.com/#" + c);
            links.add("https://ex" + c + "ample.com/");
            links.add("http://example.com:8080/" + c);
            links.add("https://example.com" + c);
        }
        for (String link : links) {
            System.out.println(verdict(link) + "\t" + escape(link));
        }
    }

    static String verdict(String link) {
        try {
            String scheme = new URI(link).getScheme();
            if (scheme == null) {
                return "reject";
            }
            scheme = scheme.toLowerCase(Locale.ROOT);
            return scheme.equals("http") || scheme.equals("https") ? "accept" : "reject";
        } catch (Exception e) {
            return "reject";
        }
    }

    static String escape(String link) {
        StringBuilder out = new StringBuilder();
        for (char c : link.toCharArray()) {
            if (c > 0x20 && c < 0x7f && c != '\\') {
                out.append(c);
            } else {
                out.append(String.format("\\u%04x", (int) c));
            }
        }
        return out.toString();
    }
}
