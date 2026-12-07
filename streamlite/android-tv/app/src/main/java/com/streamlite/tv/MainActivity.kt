package com.streamlite.tv

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import com.streamlite.tv.ui.AppRoot
import com.streamlite.tv.ui.theme.StreamLiteTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        setContent {
            StreamLiteTheme {
                AppRoot()
            }
        }
    }
}
