import java.util.Random;
public class SlimeCheck {
    public static void main(String[] args) {
        long seed = 0;
        int[] xs = {0, 1, 0, -1, 3, -6, 10};
        int[] zs = {0, 0, 1, 0, 3, -2, 7};
        for (int i = 0; i < xs.length; i++) {
            int cx = xs[i];
            int cz = zs[i];
            Random rnd = new Random(seed +
                (long) (cx * cx * 0x4c1906) +
                (long) (cx * 0x5ac0db) +
                (long) (cz * cz) * 0x4307a7L +
                (long) (cz * 0x5f24f) ^ 0x3ad8025f);
            System.out.printf("(%d, %d) = %b\n", cx, cz, rnd.nextInt(10) == 0);
        }
    }
}

