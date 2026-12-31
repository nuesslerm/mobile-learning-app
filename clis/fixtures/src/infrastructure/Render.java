import java.awt.Color;
import java.awt.Font;
import java.awt.RenderingHints;
import java.awt.image.BufferedImage;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import javax.imageio.ImageIO;

class Render {
    public static void main(String[] args) throws Exception {
        var lines = new ArrayList<String>();
        String text = new String(System.in.readAllBytes(), StandardCharsets.UTF_8);
        for (String line : text.split("\\R", -1)) {
            do {
                int end = line.offsetByCodePoints(0, Math.min(68, line.codePointCount(0, line.length())));
                lines.add(line.substring(0, end));
                if (lines.size() > 224) throw new IllegalArgumentException("Text exceeds one screenshot");
                line = line.substring(end);
            } while (!line.isEmpty());
        }
        var image = new BufferedImage(1280, Math.max(240, lines.size() * 36 + 96), BufferedImage.TYPE_INT_RGB);
        var graphics = image.createGraphics();
        try {
            graphics.setColor(Color.WHITE);
            graphics.fillRect(0, 0, image.getWidth(), image.getHeight());
            graphics.setColor(Color.BLACK);
            graphics.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 28));
            graphics.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
            for (int i = 0; i < lines.size(); i++) graphics.drawString(lines.get(i), 48, 76 + i * 36);
        } finally {
            graphics.dispose();
        }
        // ImageIO's File overload replaces the inode still held by the cache.
        try (var dest = new FileOutputStream(args[0])) {
            if (!ImageIO.write(image, "png", dest)) throw new IllegalStateException("PNG encoder missing");
        }
    }
}
