package app.kokogram

import org.junit.Assert.assertEquals
import org.junit.Test

class PictureSizeTest {
    @Test fun smallImagesUseTheMessageColumn() {
        assertEquals(300f to 200f, picturePreviewSize(60, 40, 300f))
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
}
