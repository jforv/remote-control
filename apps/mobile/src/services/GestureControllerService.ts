import type { ControllerStatusDto, InteractionMode } from "@slidedeck/shared-types";
import type { IRemoteClientService } from "./RemoteClientService.js";

export interface IGestureController {
  onSwipeNext(): Promise<ControllerStatusDto>;
  onSwipePrev(): Promise<ControllerStatusDto>;
  onTwoFingerBlank(): Promise<ControllerStatusDto>;
  setMode(mode: InteractionMode): Promise<ControllerStatusDto>;
}

export class GestureControllerService implements IGestureController {
  constructor(private readonly client: IRemoteClientService) {}

  onSwipeNext(): Promise<ControllerStatusDto> {
    return this.client.dispatchGesture("SwipeLeft");
  }

  onSwipePrev(): Promise<ControllerStatusDto> {
    return this.client.dispatchGesture("SwipeRight");
  }

  onTwoFingerBlank(): Promise<ControllerStatusDto> {
    return this.client.dispatchGesture("TwoFingerTap");
  }

  setMode(mode: InteractionMode): Promise<ControllerStatusDto> {
    return this.client.setInteractionMode(mode);
  }
}
