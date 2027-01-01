// outbound-policy-client: billing
import java.net.URI;
import java.net.http.HttpRequest;
import java.util.List;
import java.util.Map;

class Billing {
    void requests(String destination) {
        HttpRequest.newBuilder(URI.create("https://notify.example/v1/invoices"))
            .POST(HttpRequest.BodyPublishers.noBody()).build();
        HttpRequest.newBuilder(URI.create("https://notify.example/v1/invoices"))
            .GET().build();
        HttpRequest.newBuilder(URI.create(destination)).GET().build();
    }

    void collections(Map<String, Integer> counts, List<String> names) {
        counts.put("invoices", 1);
        counts.get("invoices");
        names.get(0);
    }
}
