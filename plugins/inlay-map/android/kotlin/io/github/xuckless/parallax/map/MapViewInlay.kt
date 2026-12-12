// Google's map: docs/inlay-media-android.md.
//
// The key check, the touch claim, the idle listener and markers kept by id are ported from expo/exact
// packages/maps/android/Maps.kt @ dab9715. Copyright (c) 2026 650 Industries, Inc. (Expo). MIT, see
// third_party/exact/LICENSE.
package io.github.xuckless.parallax.map

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.content.ComponentCallbacks
import android.content.Context
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Color
import android.util.Log
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.findViewTreeLifecycleOwner
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.maps.CameraUpdate
import com.google.android.gms.maps.CameraUpdateFactory
import com.google.android.gms.maps.GoogleMap
import com.google.android.gms.maps.GoogleMapOptions
import com.google.android.gms.maps.MapView
import com.google.android.gms.maps.MapsInitializer
import com.google.android.gms.maps.model.BitmapDescriptorFactory
import com.google.android.gms.maps.model.CameraPosition
import com.google.android.gms.maps.model.LatLng
import com.google.android.gms.maps.model.MapColorScheme
import com.google.android.gms.maps.model.MapStyleOptions
import com.google.android.gms.maps.model.MarkerOptions
import com.google.android.gms.maps.model.PolygonOptions
import com.google.android.gms.maps.model.PolylineOptions
import io.github.xuckless.parallax.inlay.Insets
import io.github.xuckless.parallax.inlay.ScreenProximity

private const val TAG = "ParallaxMap"

/** The app's own `<meta-data>` in its manifest, where the Maps SDK reads it. */
private const val KEY = "com.google.android.geo.API_KEY"

/** A quiet map under the app's own drawing, as MapKit's muted one: less colour, no shops. */
private const val QUIET = """[
  {"stylers": [{"saturation": -70}, {"lightness": 15}]},
  {"featureType": "poi", "elementType": "labels", "stylers": [{"visibility": "off"}]},
  {"featureType": "transit", "elementType": "labels", "stylers": [{"visibility": "off"}]}
]"""

/** A style → Google's map type and its JSON styling. */
private val STYLES: Map<MapStyle, Pair<Int, String?>> = mapOf(
    MapStyle.Standard to (GoogleMap.MAP_TYPE_NORMAL to null),
    MapStyle.Muted to (GoogleMap.MAP_TYPE_NORMAL to QUIET),
    MapStyle.Satellite to (GoogleMap.MAP_TYPE_SATELLITE to null),
    MapStyle.Hybrid to (GoogleMap.MAP_TYPE_HYBRID to null),
)

/** How long, in milliseconds, the app's placeholder covers a map whose tiles are still coming. */
private const val PATIENCE = 4000L

private fun MapCoordinate.point() = LatLng(latitude, longitude)

private fun LatLng.place() = MapCoordinate(latitude, longitude)

/** What is drawn on the map, by the app's ids: only what differs is touched. */
private class Drawn<T, S>(
    private val id: (T) -> String,
    private val add: (T) -> S?,
    private val change: (S, T) -> Unit,
    private val remove: (S) -> Unit,
) {
    private val shapes = HashMap<String, Pair<T, S>>()

    fun set(items: List<T>) {
        val next = items.associateBy(id)
        for (gone in shapes.keys - next.keys) shapes.remove(gone)?.let { remove(it.second) }
        for ((id, item) in next) {
            val (old, shape) = shapes[id] ?: (null to (add(item) ?: continue))
            if (old != null && old != item) change(shape, item)
            shapes[id] = item to shape
        }
    }
}

class MapViewInlay(context: Context) : MapViewInlayBase(context), LifecycleOwner {
    override val view = FrameLayout(context)

    private val density = context.resources.displayMetrics.density

    /** The Activity's, held at stopped while the map is far out of sight: it then draws nothing and fetches nothing. */
    override val lifecycle = LifecycleRegistry(this)
    private var proximity = ScreenProximity.Visible
    private val activity = (context as Activity).window.decorView.findViewTreeLifecycleOwner()
    private val follow = LifecycleEventObserver { _, _ -> live() }

    private val google: MapView? = if (keyed()) make() else null

    /** Null until the SDK has it. */
    private var map: GoogleMap? = null

    private var moving = false

    private val patience = Runnable(::firstFrameDrawn)

    private val memory = object : ComponentCallbacks {
        override fun onConfigurationChanged(configuration: Configuration) {}

        @Deprecated("the SDK still wants it")
        override fun onLowMemory() {
            google?.onLowMemory()
        }
    }

    init {
        if (google != null) {
            view.addView(google, ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
            lifecycle.addObserver(LifecycleEventObserver { _, event -> forward(google, event) })
            activity?.lifecycle?.addObserver(follow)
            live()
            context.registerComponentCallbacks(memory)
            google.getMapAsync(::ready)
        }
    }

    private fun keyed(): Boolean =
        context.packageManager.getApplicationInfo(context.packageName, PackageManager.GET_META_DATA)
            .metaData?.getString(KEY).isNullOrEmpty().not()

    private fun make() = MapView(
        context,
        GoogleMapOptions().mapColorScheme(MapColorScheme.FOLLOW_SYSTEM).mapToolbarEnabled(false).zoomControlsEnabled(false),
    )

    private fun live() {
        val most = if (proximity == ScreenProximity.Far) Lifecycle.State.CREATED else Lifecycle.State.RESUMED
        lifecycle.currentState = minOf(activity?.lifecycle?.currentState ?: most, most)
    }

    private fun forward(google: MapView, event: Lifecycle.Event) =
        when (event) {
            Lifecycle.Event.ON_CREATE -> google.onCreate(null)
            Lifecycle.Event.ON_START -> google.onStart()
            Lifecycle.Event.ON_RESUME -> {
                google.onResume()
                // The person may have answered the permission's dialog.
                setShowUserLocation(props.showUserLocation)
            }
            Lifecycle.Event.ON_PAUSE -> google.onPause()
            Lifecycle.Event.ON_STOP -> google.onStop()
            Lifecycle.Event.ON_DESTROY -> google.onDestroy()
            Lifecycle.Event.ON_ANY -> {}
        }

    override fun screenProximityChanged(proximity: ScreenProximity) {
        this.proximity = proximity
        if (google != null) live()
    }

    private fun ready(map: GoogleMap) {
        this.map = map
        map.uiSettings.isMyLocationButtonEnabled = false
        map.setOnMapClickListener { sendMapTappedEvent(it.place()) }
        map.setOnMarkerClickListener { marker ->
            (marker.tag as? String)?.let(::sendMarkerTappedEvent)
            false
        }
        // The app's own moves are the developer's; a gesture, a double tap and a marker's recentring are the person's.
        map.setOnCameraMoveStartedListener { moving = it != GoogleMap.OnCameraMoveStartedListener.REASON_DEVELOPER_ANIMATION }
        map.setOnCameraIdleListener {
            if (moving) sendCameraMovedByUserEvent(map.cameraPosition.camera())
            moving = false
        }
        map.setOnMapLoadedCallback(::firstFrameDrawn)
        // Without a network the tiles never come, and that callback neither.
        view.postDelayed(patience, PATIENCE)
        // The centre is of what the insets leave.
        setContentInsets(props.contentInsets)
        setCamera(props.camera)
        setStyle(props.style)
        setMarkers(props.markers)
        setLines(props.lines)
        setAreas(props.areas)
        setShowUserLocation(props.showUserLocation)
        setScrollGestureEnabled(props.scrollGestureEnabled)
        setZoomGestureEnabled(props.zoomGestureEnabled)
        setRotateGestureEnabled(props.rotateGestureEnabled)
        setPitchGestureEnabled(props.pitchGestureEnabled)
    }

    private var told = false

    /** Not from the constructor: Rust doesn't know the view until it has it. */
    override fun propsChanged() {
        if (told) return
        told = true
        val why = if (google == null) {
            // The SDK itself throws without one.
            "no map: the app's manifest has no $KEY meta-data (docs/inlay-media-android.md)"
        } else {
            val play = MapsInitializer.initialize(context)
            if (play == ConnectionResult.SUCCESS) return
            "no map: Google Play services answered ${ConnectionResult(play)}"
        }
        Log.e(TAG, why)
        viewFailed(why)
    }

    // Props.

    private fun MapCamera.update(): CameraUpdate = CameraUpdateFactory.newCameraPosition(
        CameraPosition(
            center.point(),
            zoomLevel.toFloat(),
            pitchDegrees.toFloat().coerceIn(0f, 90f),
            bearingDegrees.toFloat(),
        ),
    )

    private fun CameraPosition.camera() =
        MapCamera(target.place(), zoom.toDouble(), bearing.toDouble(), tilt.toDouble())

    override fun setCamera(camera: MapCamera) {
        map?.moveCamera(camera.update())
    }

    override fun animateCameraTo(value: MapCamera) {
        map?.animateCamera(value.update())
    }

    override fun setStyle(style: MapStyle) {
        val (type, json) = STYLES.getValue(style)
        map?.mapType = type
        map?.setMapStyle(json?.let(::MapStyleOptions))
    }

    private fun icon(marker: MapMarker) = marker.color?.let {
        val hsv = FloatArray(3)
        Color.colorToHSV(it, hsv)
        BitmapDescriptorFactory.defaultMarker(hsv[0])
    }

    private val markers = Drawn<MapMarker, com.google.android.gms.maps.model.Marker>(
        MapMarker::id,
        add = { marker ->
            // The icon only once there is a map (`ready` sets the markers again): its factory throws until then, and for
            // good without a key.
            map?.addMarker(
                MarkerOptions().position(marker.coordinate.point())
                    .title(marker.title.ifEmpty { null }).icon(icon(marker)),
            )?.also { it.tag = marker.id }
        },
        change = { shown, marker ->
            shown.position = marker.coordinate.point()
            shown.title = marker.title.ifEmpty { null }
            shown.setIcon(icon(marker))
        },
        remove = { it.remove() },
    )

    private val lines = Drawn<MapLine, com.google.android.gms.maps.model.Polyline>(
        MapLine::id,
        add = { line ->
            val options = PolylineOptions().addAll(line.points.map(MapCoordinate::point))
                .color(line.color).width(line.width.px())
            map?.addPolyline(options)
        },
        change = { shown, line ->
            shown.points = line.points.map(MapCoordinate::point)
            shown.color = line.color
            shown.width = line.width.px()
        },
        remove = { it.remove() },
    )

    private val areas = Drawn<MapArea, com.google.android.gms.maps.model.Polygon>(
        MapArea::id,
        add = { area ->
            val options = PolygonOptions().addAll(area.points.map(MapCoordinate::point))
                .fillColor(area.fillColor).strokeColor(area.strokeColor).strokeWidth(area.strokeWidth.px())
            map?.addPolygon(options)
        },
        change = { shown, area ->
            shown.points = area.points.map(MapCoordinate::point)
            shown.fillColor = area.fillColor
            shown.strokeColor = area.strokeColor
            shown.strokeWidth = area.strokeWidth.px()
        },
        remove = { it.remove() },
    )

    private fun Double.px() = (this * density).toFloat()

    override fun setMarkers(markers: List<MapMarker>) = this.markers.set(markers)

    override fun setLines(lines: List<MapLine>) = this.lines.set(lines)

    /** Google refuses an area with no corner. */
    override fun setAreas(areas: List<MapArea>) = this.areas.set(areas.filter { it.points.isNotEmpty() })

    @SuppressLint("MissingPermission")
    override fun setShowUserLocation(showUserLocation: Boolean) {
        val allowed = LOCATIONS.any { context.checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED }
        map?.isMyLocationEnabled = showUserLocation && allowed
    }

    override fun setScrollGestureEnabled(scrollGestureEnabled: Boolean) {
        map?.uiSettings?.isScrollGesturesEnabled = scrollGestureEnabled
    }

    override fun setZoomGestureEnabled(zoomGestureEnabled: Boolean) {
        map?.uiSettings?.isZoomGesturesEnabled = zoomGestureEnabled
    }

    override fun setRotateGestureEnabled(rotateGestureEnabled: Boolean) {
        map?.uiSettings?.isRotateGesturesEnabled = rotateGestureEnabled
    }

    override fun setPitchGestureEnabled(pitchGestureEnabled: Boolean) {
        map?.uiSettings?.isTiltGesturesEnabled = pitchGestureEnabled
    }

    override fun setContentInsets(contentInsets: Insets) {
        fun px(side: Double) = (side * density).toInt()
        map?.setPadding(px(contentInsets.left), px(contentInsets.top), px(contentInsets.right), px(contentInsets.bottom))
    }

    override fun willBeDestroyed() {
        if (google == null) return
        view.removeCallbacks(patience)
        activity?.lifecycle?.removeObserver(follow)
        context.unregisterComponentCallbacks(memory)
        lifecycle.currentState = Lifecycle.State.DESTROYED
    }

    private companion object {
        val LOCATIONS =
            listOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION)
    }
}
