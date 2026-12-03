<script lang="ts">
  import type { HueStatusDto, OutlookConnectionDto, SettingsDto } from '$lib/api';
  import type { WeatherBannerStyle } from '$lib/weatherBanner';

  import DashboardPreview from '$lib/components/DashboardPreview.svelte';
  import type { FieldAppearance } from '$lib/livingField/appearance';
  import BackgroundSection from '$lib/components/settings/BackgroundSection.svelte';
  import type { BackgroundMotif } from '$lib/animatedBackgrounds';
  import DashboardWidgetsSection from '$lib/components/settings/DashboardWidgetsSection.svelte';

  type HeosPlayerDto = { pid: number; name: string; model?: string };
  type HeosGroupPlayerDto = { name: string; pid: number; role?: 'leader' | 'member' | string };
  type HeosGroupDto = { name: string; gid: number | string; players: HeosGroupPlayerDto[] };

  export let authed: boolean;
  export let settings: SettingsDto | null;

  export let outlookConnections: OutlookConnectionDto[];

  export let weatherLocation: string;
  export let weatherBannerStyle: WeatherBannerStyle;

  export let holidaysEnabled: boolean;

  export let todoEnabled: boolean;

  export let hueEnabled: boolean;
  export let hueStatus: HueStatusDto | null;
  export let hueStatusLoading: boolean;
  export let refreshHueStatus: () => void | Promise<void>;
  export let huePairing: boolean;
  export let huePairError: string | null;
  export let huePairMessage: string | null;
  export let pairHue: () => void | Promise<void>;

  export let todoListNamesText: string;

  export let todoDefaultConnectionId: number | null;

  export let newsEnabled: boolean;

  export let scribbleEnabled: boolean;

  export let scribbleStandbySeconds: number;

  export let scribblePaperLook: boolean;

  export let newsFeeds: import('$lib/api').NewsFeedId[];
  export let newsLinkTarget: import('$lib/api').NewsLinkTarget;

  export let clockStyle: import('$lib/clockStyle').ClockStyle;

  export let edgeBaseUrl: string;
  export let edgeToken: string;
  export let edgePlayerWidgetEnabled: boolean;

  export let openEdgeSetup: () => void;

  export let testEdgeConnection: () => void | Promise<void>;
  export let edgeTestBusy: boolean;
  export let edgeTestMessage: string | null;
  export let edgeTestOk: boolean | null;

  export let edgeHeosEnabled: boolean;

  export let edgeHeosHosts: string;
  export let isLocalhostUrl: (value: string) => boolean;

  export let dashboardGlassBlurEnabled: boolean;

  export let dashboardTextStyle: import('$lib/clockStyle').ClockStyle;

  export let dashboardBgDimming: number;

  export let heosGroupPlayers: HeosPlayerDto[];
  export let heosGroupSelected: Record<string, boolean>;
  export let heosGroupBusy: boolean;
  export let heosGroupError: string | null;
  export let heosGroupMessage: string | null;

  export let heosGroups: HeosGroupDto[];
  export let heosGroupsLoaded: boolean;
  export let heosGroupsBusy: boolean;
  export let heosGroupsError: string | null;
  export let heosGroupsMessage: string | null;

  export let loadHeosGroups: () => void | Promise<void>;
  export let loadHeosPlayersForGrouping: () => void | Promise<void>;
  export let createHeosGroup: () => void | Promise<void>;
  export let dissolveHeosGroup: () => void | Promise<void>;
  export let dissolveHeosGroupByPid: (pid: number) => void | Promise<void>;
  export let getHeosGroupLeaderPid: (g: HeosGroupDto) => number | null;

  export let backgroundRotateEnabled: boolean;
  export let backgroundAlpineCloudsEnabled: boolean;
  export let backgroundAnimationMotif: BackgroundMotif;
  export let backgroundLivingFieldEnabled: boolean;
  export let livingFieldAppearance: FieldAppearance;

  export let backgroundRotateImages: string[];
  export let toggleBackgroundRotateImage: (filename: string) => void;

  export let uploadFiles: File[];
  export let savingBg: boolean;
  export let uploadProgress: number;
  export let uploadTotalLabel: string | null;
  export let uploadError: string | null;

  export let folderInputEl: HTMLInputElement | null;

  export let onChooseUploadFilesFrom: (source: 'files' | 'folder', files: FileList | null | undefined) => void;
  export let doUpload: () => void | Promise<void>;
  export let selectedBackground: string | null;
  export let chooseBg: (filename: string) => void | Promise<void>;

  export let deletingBg: boolean;
  export let requestDeleteBg: (filename: string) => void;

  let highlightWidget: string | null = null;
</script>

<section class="mb-8" id="section-dashboard">
  <h2 class="text-lg font-semibold text-white/90 mb-4">Dashboard Widgets</h2>

  <div class="md:flex md:gap-4">
    <div class="flex-1 space-y-4">
      <div id="section-weather">
        <DashboardWidgetsSection
          {authed}
          {settings}
          {outlookConnections}
          bind:weatherLocation
          bind:weatherBannerStyle
          bind:holidaysEnabled
          bind:todoEnabled
          bind:hueEnabled
          {hueStatus}
          {hueStatusLoading}
          {refreshHueStatus}
          {huePairing}
          {huePairError}
          {huePairMessage}
          {pairHue}
          bind:todoListNamesText
          bind:todoDefaultConnectionId
          bind:newsEnabled
          bind:scribbleEnabled
          bind:scribbleStandbySeconds
          bind:scribblePaperLook
          bind:newsFeeds
          bind:newsLinkTarget
          bind:clockStyle
          bind:edgeBaseUrl
          bind:edgeToken
          bind:edgePlayerWidgetEnabled
          {openEdgeSetup}
          {testEdgeConnection}
          {edgeTestBusy}
          {edgeTestMessage}
          {edgeTestOk}
          bind:edgeHeosEnabled
          bind:edgeHeosHosts
          {isLocalhostUrl}
          bind:dashboardGlassBlurEnabled
          bind:dashboardTextStyle
          bind:dashboardBgDimming
          {heosGroupPlayers}
          {heosGroupSelected}
          {heosGroupBusy}
          {heosGroupError}
          {heosGroupMessage}
          {heosGroups}
          {heosGroupsLoaded}
          {heosGroupsBusy}
          {heosGroupsError}
          {heosGroupsMessage}
          {loadHeosGroups}
          {loadHeosPlayersForGrouping}
          {createHeosGroup}
          {dissolveHeosGroup}
          {dissolveHeosGroupByPid}
          {getHeosGroupLeaderPid}
          bind:highlightWidget
          previewClass="mb-6 md:hidden"
        />
      </div>

      <BackgroundSection
        {authed}
        {settings}
        bind:backgroundRotateEnabled
        bind:backgroundAlpineCloudsEnabled
        bind:backgroundAnimationMotif
        bind:backgroundLivingFieldEnabled
        bind:livingFieldAppearance
        bind:backgroundRotateImages
        toggleRotateImage={toggleBackgroundRotateImage}
        {uploadFiles}
        {savingBg}
        {uploadProgress}
        {uploadTotalLabel}
        {uploadError}
        bind:folderInputEl
        {onChooseUploadFilesFrom}
        {doUpload}
        {selectedBackground}
        {chooseBg}
        {deletingBg}
        {requestDeleteBg}
      />
    </div>

    <!-- Sticky Vorschau (nur Desktop) -->
    <div class="hidden md:block md:w-80 md:shrink-0">
      <div class="sticky top-4">
        <DashboardPreview
          weatherEnabled={true}
          todoEnabled={todoEnabled}
          newsEnabled={newsEnabled}
          scribbleEnabled={scribbleEnabled}
          musicEnabled={edgePlayerWidgetEnabled}
          {highlightWidget}
        />
      </div>
    </div>
  </div>
</section>
