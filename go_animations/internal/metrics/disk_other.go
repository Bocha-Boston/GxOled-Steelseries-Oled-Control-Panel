//go:build !windows

package metrics

import "github.com/shirou/gopsutil/v4/disk"

// diskIOCounters uses gopsutil on the platforms where its disk package changes nothing (see disk_windows.go).
func diskIOCounters() (map[string]DiskStat, error) {
	stats, err := disk.IOCounters()
	if err != nil {
		return nil, err
	}
	result := make(map[string]DiskStat, len(stats))
	for name, s := range stats {
		result[name] = DiskStat{Name: name, ReadBytes: s.ReadBytes, WriteBytes: s.WriteBytes}
	}
	return result, nil
}
