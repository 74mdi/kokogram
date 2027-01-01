package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Test

/** The box is a cap, not a fill: a picture is drawn at the smaller of its own size and the box, aspect kept, never cropped. */
class PictureSizeTest {
    @Test fun aSmallPictureIsDrawnAtItsOwnSize() {
        // The old rule blew this up to 300 by 200. A 60 pixel picture is a small picture.
        assertEquals(60f to 40f, picturePreviewSize(60, 40, 300f))
    }

    @Test fun aTinyPictureIsNotBlownUp() {
        assertEquals(24f to 24f, picturePreviewSize(24, 24, 320f))
    }

    @Test fun portraitsStayWithinTheHeightLimit() {
        assertEquals(140f to 280f, picturePreviewSize(1000, 2000, 400f))
    }

    @Test fun wideImagesKeepTheirAspectRatio() {
        assertEquals(320f to 80f, picturePreviewSize(4000, 1000, 600f))
    }

    @Test fun narrowColumnsNeverOverflow() {
        assertEquals(100f to 100f, picturePreviewSize(500, 500, 100f))
    }

    @Test fun pixelsAreDividedByTheScreensDensityBeforeTheCapIsApplied() {
        // 96 pixels on a 3x screen is 32 dp, and 32 dp is drawn as the same 96 pixels. Without the division it would be 96 dp
        // and 288 pixels on the glass: an upscale wearing the picture's own size as a disguise.
        assertEquals(32f to 32f, picturePreviewSize(96, 96, 320f, 3f))
        // And a large picture still caps at the box, in dp, whatever the density.
        val (w, h) = picturePreviewSize(1600, 1200, 320f, 3f)
        assertEquals(320f, w, 0.01f)
        assertEquals(240f, h, 0.01f)
    }
}
