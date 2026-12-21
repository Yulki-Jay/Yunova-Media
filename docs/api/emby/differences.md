# Emby 差异记录

> 自动生成；执行 `python3 -I scripts/emby_contract.py rebuild` 重建，`python3 -I scripts/emby_contract.py check` 检查。不要手改生成文件。

## 版本与证据边界

- 种子声明版本：4.1.1.0；目标：4.10.3.0。
- 目标实例未提供，无法计算新增、删除、变更或真实行为差异；不是“零差异”。
- 未解决差异数量未知；别名、格式、授权功能、插件边界、WS 消息与媒体行为均待核对。
- 原始规格含第三方示例 servers URL，只存档，不访问、不作为测试目标。
- HTTP 仅识别 OpenAPI 3.0 的八种标准方法；summary/description/parameters/$ref/x-* 等非操作字段保留或登记，绝不计作路由。
- 引用原样保留且不联网解析；schema 引用不代表已生成或执行契约测试。

## 静态文档缺项（不是已确认的目标服务端缺陷）

| 操作 | 缺项或检查限制 |
| --- | --- |
| GET /Albums/{Id}/InstantMix | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Albums/{Id}/Similar | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Artists | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Artists/AlbumArtists | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Artists/InstantMix | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Artists/Prefixes | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Artists/{Id}/Similar | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Artists/{Name} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Artists/{Name}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Artists/{Name}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Artists/{Name}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Artists/{Name}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Audio/{Id}/hls1/{PlaylistId}/{SegmentId}.{SegmentContainer} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Audio/{Id}/hls1/{PlaylistId}/{SegmentId}.{SegmentContainer} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Audio/{Id}/main.m3u8 | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Audio/{Id}/master.m3u8 | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Audio/{Id}/master.m3u8 | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Audio/{Id}/stream | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Audio/{Id}/stream | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Audio/{Id}/stream.{Container} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Audio/{Id}/stream.{Container} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Audio/{Id}/universal | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Audio/{Id}/universal | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Audio/{Id}/universal.{Container} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Audio/{Id}/universal.{Container} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /AudioCodecs | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Auth/Keys | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Auth/Keys | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Auth/Keys/{Key} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Auth/Providers | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Branding/Configuration | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Branding/Css | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Branding/Css.css | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Channels | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Channels/Items/Latest | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Channels/{Id}/Items | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Collections | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Collections/{Id}/Items | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Collections/{Id}/Items | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Connect/Exchange | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Connect/Pending | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Containers | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Devices | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Devices | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Devices/CameraUploads | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Devices/CameraUploads | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Devices/Info | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Devices/Options | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Devices/Options | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /DisplayPreferences/{DisplayPreferencesId} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /DisplayPreferences/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Dlna/ProfileInfos | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Dlna/Profiles | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Dlna/Profiles/Default | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Dlna/Profiles/{Id} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Dlna/Profiles/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Dlna/Profiles/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Dlna/icons/{Filename} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Dlna/{UuId}/connectionmanager/connectionmanager | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Dlna/{UuId}/connectionmanager/connectionmanager.xml | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Dlna/{UuId}/connectionmanager/control | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Dlna/{UuId}/contentdirectory/contentdirectory | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Dlna/{UuId}/contentdirectory/contentdirectory.xml | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Dlna/{UuId}/contentdirectory/control | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Dlna/{UuId}/description | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Dlna/{UuId}/description.xml | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Dlna/{UuId}/icons/{Filename} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Encoding/CodecConfiguration/Defaults | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Encoding/CodecInformation/Video | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Environment/DefaultDirectoryBrowser | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Environment/DirectoryContents | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Environment/Drives | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Environment/NetworkDevices | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Environment/NetworkShares | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Environment/ParentPath | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Environment/ValidatePath | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /GameGenres | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /GameGenres/{Name} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /GameGenres/{Name}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /GameGenres/{Name}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /GameGenres/{Name}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /GameGenres/{Name}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Games/SystemSummaries | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Games/{Id}/Similar | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Genres | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Genres/{Name} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Genres/{Name}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Genres/{Name}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Genres/{Name}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Genres/{Name}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Images/General | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Images/General/{Name}/{Type} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Images/MediaInfo | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Images/MediaInfo/{Theme}/{Name} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Images/Ratings | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Images/Ratings/{Theme}/{Name} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Images/Remote | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Items | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/Counts | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/File | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/Filters | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/Filters2 | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/Prefixes | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/RemoteSearch/Apply/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/RemoteSearch/Book | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/RemoteSearch/BoxSet | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/RemoteSearch/Game | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/RemoteSearch/Image | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/RemoteSearch/Movie | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/RemoteSearch/MusicAlbum | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/RemoteSearch/MusicArtist | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/RemoteSearch/MusicVideo | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/RemoteSearch/Person | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/RemoteSearch/Series | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/RemoteSearch/Trailer | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Items/{Id} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/Ancestors | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/CriticReviews | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/DeleteInfo | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/Download | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/ExternalIdInfos | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/File | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/Images | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Items/{Id}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Items/{Id}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/{Id}/Images/{Type} | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Items/{Id}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Items/{Id}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/{Id}/Images/{Type}/{Index} | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/{Id}/Images/{Type}/{Index}/Index | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/Images/{Type}/{Index}/{Tag}/{Format}/{MaxWidth}/{MaxHeight}/{PercentPlayed}/{UnplayedCount} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Items/{Id}/Images/{Type}/{Index}/{Tag}/{Format}/{MaxWidth}/{MaxHeight}/{PercentPlayed}/{UnplayedCount} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/InstantMix | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/PlaybackInfo | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/{Id}/PlaybackInfo | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/{Id}/Refresh | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/RemoteImages | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/{Id}/RemoteImages/Download | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/RemoteImages/Providers | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/RemoteSearch/Subtitles/{Language} | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/{Id}/RemoteSearch/Subtitles/{SubtitleId} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/Similar | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/ThemeMedia | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/ThemeSongs | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/ThemeVideos | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{Id}/ThumbnailSet | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Items/{ItemId} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Items/{ItemId}/MetadataEditor | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Libraries/AvailableOptions | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Library/Media/Updated | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Library/MediaFolders | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Library/Movies/Added | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Library/Movies/Updated | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Library/PhysicalPaths | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Library/Refresh | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Library/SelectableMediaFolders | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Library/Series/Added | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Library/Series/Updated | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Library/VirtualFolders | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Library/VirtualFolders | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Library/VirtualFolders | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Library/VirtualFolders/LibraryOptions | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Library/VirtualFolders/Name | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Library/VirtualFolders/Paths | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Library/VirtualFolders/Paths | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Library/VirtualFolders/Paths/Update | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /LiveStreams/Close | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /LiveStreams/MediaInfo | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /LiveStreams/Open | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /LiveTv/ChannelMappingOptions | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/ChannelMappingOptions | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /LiveTv/ChannelMappingOptions | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| OPTIONS /LiveTv/ChannelMappingOptions | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| PATCH /LiveTv/ChannelMappingOptions | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /LiveTv/ChannelMappingOptions | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| PUT /LiveTv/ChannelMappingOptions | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| TRACE /LiveTv/ChannelMappingOptions | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /LiveTv/ChannelMappings | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/ChannelMappings | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /LiveTv/ChannelMappings | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| OPTIONS /LiveTv/ChannelMappings | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| PATCH /LiveTv/ChannelMappings | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /LiveTv/ChannelMappings | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| PUT /LiveTv/ChannelMappings | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| TRACE /LiveTv/ChannelMappings | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Channels | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Channels/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/GuideInfo | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Info | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /LiveTv/ListingProviders | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/ListingProviders | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /LiveTv/ListingProviders | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/ListingProviders/Available | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/ListingProviders/Default | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/ListingProviders/Lineups | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/ListingProviders/SchedulesDirect/Countries | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/LiveRecordings/{Id}/stream | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/LiveStreamFiles/{Id}/stream.{Container} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Programs | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /LiveTv/Programs | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Programs/Recommended | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Programs/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Recordings | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Recordings/Folders | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Recordings/Groups | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Recordings/Groups/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Recordings/Series | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /LiveTv/Recordings/{Id} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Recordings/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/SeriesTimers | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /LiveTv/SeriesTimers | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /LiveTv/SeriesTimers/{Id} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/SeriesTimers/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /LiveTv/SeriesTimers/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Timers | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /LiveTv/Timers | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Timers/Defaults | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /LiveTv/Timers/{Id} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Timers/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /LiveTv/Timers/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /LiveTv/TunerHosts | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/TunerHosts | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /LiveTv/TunerHosts | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/TunerHosts/Types | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /LiveTv/Tuners/Discvover | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /LiveTv/Tuners/{Id}/Reset | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Localization/Countries | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Localization/Cultures | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Localization/Options | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Localization/ParentalRatings | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Movies/Recommendations | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Movies/{Id}/Similar | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /MusicGenres | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /MusicGenres/InstantMix | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /MusicGenres/{Name} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /MusicGenres/{Name}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /MusicGenres/{Name}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /MusicGenres/{Name}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /MusicGenres/{Name}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /MusicGenres/{Name}/InstantMix | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /News/Product | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Notification/SMTP/Test/{UserID} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Notifications/Admin | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Notifications/Services | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Notifications/Types | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Notifications/{UserId} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Notifications/{UserId}/Read | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Notifications/{UserId}/Summary | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Notifications/{UserId}/Unread | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /OfficialRatings | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Packages | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Packages/Installed/{Name} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Packages/Installing/{Id} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Packages/Updates | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Packages/{Name} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Persons | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Persons/{Name} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Persons/{Name}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Persons/{Name}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Persons/{Name}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Persons/{Name}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Playback/BitrateTest | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Playlists | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Playlists/{Id}/InstantMix | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Playlists/{Id}/Items | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Playlists/{Id}/Items | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Playlists/{Id}/Items | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Playlists/{Id}/Items/{ItemId}/Move/{NewIndex} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Plugins | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Plugins/{Id} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Plugins/{Id}/Configuration | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Plugins/{Id}/Configuration | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Plugins/{Id}/Thumb | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Providers/Subtitles/Subtitles/{Id} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Reports/Activities | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Reports/Headers | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Reports/Items | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Reports/Items/Download | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /ScheduledTasks | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /ScheduledTasks/Running/{Id} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /ScheduledTasks/Running/{Id} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /ScheduledTasks/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /ScheduledTasks/{Id}/Triggers | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Search/Hints | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Sessions | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/Capabilities | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/Capabilities/Full | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/Logout | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/Playing | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/Playing/Ping | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/Playing/Progress | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/Playing/Stopped | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/{Id}/Command | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/{Id}/Command/{Command} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/{Id}/Message | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/{Id}/Playing | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/{Id}/Playing/{Command} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/{Id}/System/{Command} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Sessions/{Id}/Users/{UserId} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/{Id}/Users/{UserId} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sessions/{Id}/Viewing | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Shows/NextUp | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Shows/Upcoming | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Shows/{Id}/Episodes | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Shows/{Id}/Seasons | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Shows/{Id}/Similar | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Songs/{Id}/InstantMix | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Studios | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Studios/{Name} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Studios/{Name}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Studios/{Name}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Studios/{Name}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Studios/{Name}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /SubtitleCodecs | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sync/Data | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sync/Items/Cancel | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Sync/Items/Ready | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Sync/JobItems | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Sync/JobItems/{Id} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Sync/JobItems/{Id}/AdditionalFiles | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sync/JobItems/{Id}/Enable | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Sync/JobItems/{Id}/File | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sync/JobItems/{Id}/MarkForRemoval | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sync/JobItems/{Id}/Transferred | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sync/JobItems/{Id}/UnmarkForRemoval | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Sync/Jobs | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sync/Jobs | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Sync/Jobs/{Id} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Sync/Jobs/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sync/Jobs/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sync/OfflineActions | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Sync/Options | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Sync/Targets | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Sync/{ItemId}/Status | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Sync/{TargetId}/Items | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /System/ActivityLog/Entries | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /System/Configuration | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /System/Configuration | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /System/Configuration/{Key} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /System/Configuration/{Key} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /System/Endpoint | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /System/Info | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /System/Info/Public | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /System/Logs | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /System/Logs/Log | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /System/Ping | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /System/Ping | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /System/Restart | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /System/Shutdown | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /System/WakeOnLanInfo | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Tags | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Trailers | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Trailers/{Id}/Similar | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/AuthenticateByName | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/ForgotPassword | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/ForgotPassword/Pin | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/New | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/Public | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Users/{Id} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/{Id}/Authenticate | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/{Id}/Configuration | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Users/{Id}/Connect/Link | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/{Id}/Connect/Link | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/{Id}/EasyPassword | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Users/{Id}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/{Id}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Users/{Id}/Images/{Type} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/{Id}/Images/{Type} | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Users/{Id}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/{Id}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Users/{Id}/Images/{Type}/{Index} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/{Id}/Images/{Type}/{Index} | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/{Id}/Password | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/{Id}/Policy | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Users/{UserId}/FavoriteItems/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/{UserId}/FavoriteItems/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/{UserId}/GroupingOptions | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/{UserId}/Items | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/{UserId}/Items/Latest | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/{UserId}/Items/Resume | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/{UserId}/Items/Root | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/{UserId}/Items/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/{UserId}/Items/{Id}/Intros | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/{UserId}/Items/{Id}/LocalTrailers | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Users/{UserId}/Items/{Id}/Rating | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/{UserId}/Items/{Id}/Rating | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/{UserId}/Items/{Id}/SpecialFeatures | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Users/{UserId}/PlayedItems/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/{UserId}/PlayedItems/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Users/{UserId}/PlayingItems/{Id} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/{UserId}/PlayingItems/{Id} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Users/{UserId}/PlayingItems/{Id}/Progress | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/{UserId}/Suggestions | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Users/{UserId}/Views | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /VideoCodecs | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Videos/ActiveEncodings | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /Videos/MergeVersions | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Videos/{Id}/AdditionalParts | 引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Videos/{Id}/AlternateSources | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| DELETE /Videos/{Id}/Subtitles/{Index} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Videos/{Id}/hls/{PlaylistId}/{SegmentId}.{SegmentContainer} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Videos/{Id}/hls1/{PlaylistId}/{SegmentId}.{SegmentContainer} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Videos/{Id}/hls1/{PlaylistId}/{SegmentId}.{SegmentContainer} | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Videos/{Id}/index.bif | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Videos/{Id}/live.m3u8 | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Videos/{Id}/main.m3u8 | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Videos/{Id}/master.m3u8 | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Videos/{Id}/master.m3u8 | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Videos/{Id}/stream | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Videos/{Id}/stream | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Videos/{Id}/stream.{Container} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| HEAD /Videos/{Id}/stream.{Container} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Videos/{Id}/subtitles.m3u8 | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Videos/{Id}/{MediaSourceId}/Subtitles/{Index}/Stream.{Format} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Videos/{Id}/{MediaSourceId}/Subtitles/{Index}/{StartPositionTicks}/Stream.{Format} | 未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /Years | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /openapi | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /openapi.json | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /swagger | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /swagger.json | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/DurationHistogramReport | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/HourlyReport | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/MoviesReport | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/PlayActivity | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/TvShowsReport | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/UserPlaylist | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /user_usage_stats/import_backup | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/load_backup | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/process_list | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/resource_usage | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/save_backup | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/session_list | 引用的响应/请求体须结合 components 核对；不自动展开 |
| POST /user_usage_stats/submit_custom_query | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/type_filter_list | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/user_activity | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/user_list | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/user_manage/{Action}/{Id} | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/{BreakdownType}/BreakdownReport | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /user_usage_stats/{UserID}/{Date}/GetItems | 引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /web/ConfigurationPage | 缺少 summary；未声明媒体类型（不推定 JSON 或无响应体）；引用的响应/请求体须结合 components 核对；不自动展开 |
| GET /web/ConfigurationPages | 缺少 summary；引用的响应/请求体须结合 components 核对；不自动展开 |
