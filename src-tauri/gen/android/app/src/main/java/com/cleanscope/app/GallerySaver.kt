package com.cleanscope.app

import android.Manifest
import android.app.Activity
import android.content.ContentValues
import android.content.pm.PackageManager
import android.media.MediaScannerConnection
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import java.io.File
import java.io.IOException

/**
 * Writes snapshot JPEGs to the shared gallery under Pictures/CleanScope.
 *
 * Android 10+ uses MediaStore and needs no permission. Android 7-9 writes the file
 * directly, which needs WRITE_EXTERNAL_STORAGE; when it is missing the permission is
 * requested and the save fails with a message asking the user to try again.
 */
object GallerySaver {
  const val ALBUM = "CleanScope"
  private const val MIME_JPEG = "image/jpeg"
  private const val STORAGE_PERMISSION_REQUEST = 4201

  /** Saves [jpeg] as [displayName] and returns its content URI or file path. */
  @Throws(IOException::class, SecurityException::class)
  fun save(activity: Activity, jpeg: ByteArray, displayName: String): String =
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      saveWithMediaStore(activity, jpeg, displayName)
    } else {
      saveLegacy(activity, jpeg, displayName)
    }

  private fun saveWithMediaStore(activity: Activity, jpeg: ByteArray, displayName: String): String {
    val resolver = activity.contentResolver
    val collection = MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
    val now = System.currentTimeMillis()
    val values = ContentValues().apply {
      put(MediaStore.Images.Media.DISPLAY_NAME, displayName)
      put(MediaStore.Images.Media.MIME_TYPE, MIME_JPEG)
      put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/$ALBUM")
      put(MediaStore.Images.Media.DATE_TAKEN, now)
      // Hidden from other apps until the bytes are written.
      put(MediaStore.Images.Media.IS_PENDING, 1)
    }

    val uri = resolver.insert(collection, values)
      ?: throw IOException("Gallery refused the new photo")
    try {
      resolver.openOutputStream(uri)?.use { it.write(jpeg) }
        ?: throw IOException("Could not open the new photo for writing")
      val done = ContentValues().apply { put(MediaStore.Images.Media.IS_PENDING, 0) }
      resolver.update(uri, done, null, null)
    } catch (e: Exception) {
      resolver.delete(uri, null, null)
      throw e
    }
    return uri.toString()
  }

  @Suppress("DEPRECATION") // Public directory access is the only option before Android 10.
  private fun saveLegacy(activity: Activity, jpeg: ByteArray, displayName: String): String {
    val permission = Manifest.permission.WRITE_EXTERNAL_STORAGE
    if (activity.checkSelfPermission(permission) != PackageManager.PERMISSION_GRANTED) {
      activity.runOnUiThread {
        activity.requestPermissions(arrayOf(permission), STORAGE_PERMISSION_REQUEST)
      }
      throw SecurityException("Allow storage access, then tap Save photo again")
    }

    val dir = File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_PICTURES), ALBUM)
    if (!dir.isDirectory && !dir.mkdirs()) {
      throw IOException("Could not create ${dir.path}")
    }
    val file = File(dir, displayName)
    if (!file.createNewFile()) {
      throw IOException("${file.name} already exists")
    }
    file.writeBytes(jpeg)
    MediaScannerConnection.scanFile(activity, arrayOf(file.path), arrayOf(MIME_JPEG), null)
    return file.path
  }
}
