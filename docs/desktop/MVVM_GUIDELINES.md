# MVVM Guidelines (`CommunityToolkit.Mvvm`)

- ViewModels inherit `ObservableObject` and use `[ObservableProperty]` + `[RelayCommand]` source generators.
- Views (`.xaml` + `.xaml.cs`) contain **presentation only**—code-behind calls `InitializeComponent()` with zero business logic or database access.
- Navigation is strictly ViewModel-driven via `MainViewModel.NavigateCommand`, resolved through `DataTemplate` mappings in `App.xaml`.
- Future business modules will plug into `MainViewModel` and `App.xaml` without rewriting the application shell.
