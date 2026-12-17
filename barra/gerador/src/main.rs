// Gera ../src/bindings.rs com os tipos do Windows usados pelo Enhancer (XAML da barra + diagnostico XAML)
fn main() {
    let saida = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/bindings.rs");
    let mut b = windows_bindgen::builder();
    if std::env::args().any(|a| a == "--sistema") {
        b.input_default();
        for f in ["Windows.Foundation", "Windows.UI", "Windows.UI.Xaml"] {
            b.input(format!(r"C:\Windows\System32\WinMetadata\{f}.winmd"));
        }
    }
    b.output(saida)
        .full()
        .filters([
            // WinRT / XAML
            "Windows.UI.Xaml.UIElement",
            "Windows.UI.Xaml.FrameworkElement",
            "Windows.UI.Xaml.DependencyObject",
            "Windows.UI.Xaml.Controls.Border",
            "Windows.UI.Xaml.Controls.TextBlock",
            "Windows.UI.Xaml.Media.FontFamily",
            "Windows.UI.Xaml.Media.LinearGradientBrush",
            "Windows.UI.Xaml.Media.GradientStop",
            "Windows.UI.Xaml.Media.GradientStopCollection",
            "Windows.UI.Xaml.Controls.ToolTipService",
            "Windows.UI.Xaml.Controls.Panel",
            "Windows.UI.Xaml.Controls.Grid",
            "Windows.UI.Xaml.Controls.UIElementCollection",
            "Windows.UI.Xaml.Media.SolidColorBrush",
            "Windows.UI.Xaml.Media.Brush",
            "Windows.UI.Xaml.Media.VisualTreeHelper",
            "Windows.UI.Xaml.Media.ScaleTransform",
            "Windows.UI.Xaml.Media.TranslateTransform",
            "Windows.UI.Xaml.Media.GeneralTransform",
            "Windows.UI.Xaml.Shapes.Shape",
            "Windows.UI.Xaml.Input.PointerEventHandler",
            "Windows.UI.Xaml.Input.PointerRoutedEventArgs",
            "Windows.UI.Xaml.SizeChangedEventHandler",
            "Windows.UI.Xaml.Window",
            "Windows.UI.Input.PointerPoint",
            "Windows.UI.Core.CoreDispatcher",
            "Windows.UI.Core.DispatchedHandler",
            "Windows.UI.Color",
            "Windows.UI.Xaml.Hosting.ElementCompositionPreview",
            "Windows.UI.Composition.Visual",
            "Windows.UI.Composition.Compositor",
            "Windows.UI.Composition.CompositionObject",
            "Windows.UI.Composition.CompositionPropertySet",
            "Windows.UI.Composition.ExpressionAnimation",
            "Windows.UI.Composition.ScalarKeyFrameAnimation",
            "Windows.UI.Composition.KeyFrameAnimation",
            "Windows.UI.Composition.CompositionAnimation",
            "Windows.UI.Composition.CubicBezierEasingFunction",
            "Windows.UI.Composition.CompositionEasingFunction",
            "Windows.UI.Xaml.Media.AcrylicBrush",
            "Windows.UI.Xaml.Media.AcrylicBackgroundSource",
            "Windows.UI.Xaml.Automation.AutomationProperties",
            "Windows.Foundation.TimeSpan",
            "GetAsyncKeyState",
            "GetModuleFileNameW",
            "SHAppBarMessage",
            "APPBARDATA",
            // Diagnostico XAML e COM
            "IVisualTreeService3", "IVisualTreeService", "IVisualTreeService2", "IVisualTreeServiceCallback", "VisualElement", "ParentChildRelation", "VisualMutationType",
            "IXamlDiagnostics",
            "IVisualTreeServiceCallback2",
            "InitializeXamlDiagnosticsEx",
            "IObjectWithSite",
            "IClassFactory",
            "OutputDebugStringW",
            "FindWindowW",
            "GetWindowThreadProcessId",
            "GetCursorPos",
            "GetModuleHandleExW",
            "GET_MODULE_HANDLE_EX_FLAG_PIN",
            "GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS",
            "CLASS_E_CLASSNOTAVAILABLE",
            "CLASS_E_NOAGGREGATION",
            "E_NOINTERFACE",
        ])
        .implements(["Windows.Win32.IObjectWithSite", "Windows.Win32.IVisualTreeServiceCallback2", "Windows.Win32.IVisualTreeServiceCallback", "Windows.Win32.IClassFactory"]);
    let mudou = b.write();
    println!("bindings gerados (mudou: {mudou})");
}
