//go:build windows

package metrics

import (
	"unsafe"

	"golang.org/x/sys/windows"
)

// diskPerformance is DISK_PERFORMANCE from winioctl.h.
type diskPerformance struct {
	BytesRead           int64
	BytesWritten        int64
	ReadTime            int64
	WriteTime           int64
	IdleTime            int64
	ReadCount           uint32
	WriteCount          uint32
	QueueDepth          uint32
	SplitCount          uint32
	QueryTime           int64
	StorageDeviceNumber uint32
	StorageManagerName  [8]uint16
	_                   uint32 // padding of the C structure
}

const ioctlDiskPerformance = 0x70020

// diskIOCounters reads the byte counters of every fixed drive (C:, D: ...) with IOCTL_DISK_PERFORMANCE; it only
// reads. GxOled does not use gopsutil's disk package here: its init() writes
// HKLM\SYSTEM\CurrentControlSet\Services\PartMgr\EnableCounterForIoctl, a system setting, as soon as the helper
// starts, and its IOCounters fails for all drives when one cannot be opened (VeraCrypt, a locked BitLocker drive).
// A drive that cannot be read is simply left out.
func diskIOCounters() (map[string]DiskStat, error) {
	buf := make([]uint16, 254)
	n, err := windows.GetLogicalDriveStrings(uint32(len(buf)), &buf[0])
	if err != nil {
		return nil, err
	}
	if int(n) > len(buf) {
		n = uint32(len(buf))
	}
	out := make(map[string]DiskStat)
	for _, v := range buf[:n] {
		if v < 'A' || v > 'Z' {
			continue
		}
		path := string(rune(v)) + ":"
		root, err := windows.UTF16PtrFromString(path + `\`)
		if err != nil || windows.GetDriveType(root) != windows.DRIVE_FIXED {
			continue
		}
		device, err := windows.UTF16PtrFromString(`\\.\` + path)
		if err != nil {
			continue
		}
		// Access 0: device attributes only, no read or write access to the volume.
		h, err := windows.CreateFile(device, 0, windows.FILE_SHARE_READ|windows.FILE_SHARE_WRITE, nil, windows.OPEN_EXISTING, 0, 0)
		if err != nil {
			continue
		}
		var perf diskPerformance
		var size uint32
		err = windows.DeviceIoControl(h, ioctlDiskPerformance, nil, 0, (*byte)(unsafe.Pointer(&perf)), uint32(unsafe.Sizeof(perf)), &size, nil)
		_ = windows.CloseHandle(h)
		if err != nil {
			continue
		}
		out[path] = DiskStat{Name: path, ReadBytes: uint64(perf.BytesRead), WriteBytes: uint64(perf.BytesWritten)}
	}
	return out, nil
}
